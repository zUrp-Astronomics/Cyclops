// SOURCE: cyclops — 4_Firmware/liaison/src/engine/rate.rs, the operation of the rate offset on the line
// AUTHOR: engineer
// DATE: 2026-10-18 (#163, K4; the header says R12 and R14: 2026-10-19, #252; H4 to H6, the mount
// type blocks nothing: 2026-10-21, #201)
// STATUS: active

//! **The operation of the rate offset** (CT § 6.4 ; `7_Docs/contrat-socket-liaison.md` § 4.5 ;
//! degradation § 5.11, S71 to S88), the liaison's first that writes:
//!
//! - **`mount.set_rate_offset`** (« Poser »): the guards first, nothing on the line — the arguments
//!   checked before the queue (`ops::rates`), the hypotheses H4 to H6 here (`hypothesis_broken`,
//!   CT § 6.1) — not the mount type (H3), which blocks nothing: off alt-az, `:SXRd` may answer
//!   `0` (S72); the mark written, the lease renewed; `:SXRr,<ρ>#`, `:SXRd,<δ>#` in canonical form,
//!   δ = 0 posed as the signature; `:SXRd` answered `0`, `:SXRr,0000000000000000#` at once; then
//!   `:GXAS#`, on which it is judged. **The liaison gives back what it read**: what the pointing
//!   does of a readback that differs is the degradation's (S71 to S74), K7's.
//! - **`mount.cancel_rate_offset`** (« Annuler »): the owner on a reading younger than
//!   `‹fraîcheur›`, read if needed; Cyclops's, `:SXRr` and `:SXRd` at zero and `:GXAS#`; not
//!   Cyclops's, nothing (`sent` false). Allowed under a broken hypothesis (CT § 6.1). Closes the
//!   lease.
//! - **The lease's end** (S83, S84): the same cancellation, by the liaison itself, cause `lease`.
//! - **The opening** (S79 to S81, S85 to S88): with the mark, any rate offset read is Cyclops's and
//!   is cancelled, always — even the last pose of this liaison, its lease running [architect,
//!   2026-10-18: the offset is not kept at a reopening]; without it, at the first opening of a run,
//!   a δ that carries the signature is cancelled, another offset left and said.
//! - **The cancellation due** (CT § 6.4, « À l'ouverture » ; degradation S85, S86, S88): a
//!   cancellation of the opening that ends without zero read — an exchange failed, the session
//!   kept or not, or a readback not zero — stays due under its cause, carried by the mark
//!   (`crate::rate`); the liaison tries it again, `:SXRr` and `:SXRd` at zero and `:GXAS#`, at
//!   most once per `‹période de reprise›`, as a turn of its own work (`step`), never a wait —
//!   without a ceiling, until zero is read or a pose of Cyclops replaces it. An opening while it
//!   is due cancels again, under the same cause. It is said once, when it begins
//!   (`rate_offset_cancel_due`), and in the state (`rate_offset.cancel_due`).
//!
//! **The liaison never cancels another client's rate offset** (« Annuler », step 1), **but for R12
//! and R14** (`7_Docs/degradation-sync-teenastro.md`, the residues): at the opening, another
//! client's offset that carries the signature (R12), or that is read while the mark is there (R14),
//! is taken for Cyclops's and cancelled — and while a cancellation of the opening is due, which
//! prolongs that rule's window. It **does not refuse a pose over it** either: the pointing
//! does not ask for one (S76).

use cyclops_messages::liaison::{
    MountStatus, RateCancelCause, RateOffset, RateOwner, RatePose, RateReadback, Rates, event,
};
use cyclops_messages::{Readback, Reason, Request};
use serde_json::{Value, json};

use super::{Expect, Failure, Liaison, Out, ns};
use crate::frame::{Frame, Rate, WriteFrame, hex, ra_readback, signed};
use crate::ops::{self, Refusal};
use crate::rate::{Taken, readback, zero};
use crate::time::SystemClock;
use crate::wire::Wire;

/// Why the liaison cancels its rate offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    Request,
    Lease,
    Mark,
    Signature,
}

impl Cause {
    /// The cause of a cancellation of the opening, which may stay due.
    fn owed(self) -> Option<RateCancelCause> {
        match self {
            Cause::Mark => Some(RateCancelCause::Mark),
            Cause::Signature => Some(RateCancelCause::Signature),
            Cause::Request | Cause::Lease => None,
        }
    }

    fn of(cause: RateCancelCause) -> Cause {
        match cause {
            RateCancelCause::Mark => Cause::Mark,
            RateCancelCause::Signature => Cause::Signature,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Cause::Request => "request",
            Cause::Lease => "lease",
            Cause::Mark => "mark",
            Cause::Signature => "signature",
        }
    }
}

impl<W: Wire, C: SystemClock> Liaison<W, C> {
    // --- the line -----------------------------------------------------------------------------

    /// One exchange of a writing frame: its one-character reply, of its form.
    fn write(&mut self, frame: WriteFrame) -> Result<u8, Failure> {
        let out = Out {
            bytes: frame.bytes(),
            text: frame.text(),
            expect: Expect::OneOf(frame.replies()),
            delay: self.cfg.delay,
            source: "liaison",
            gxas: false,
        };
        self.exchange_out(&out).map(|reply| reply[0])
    }

    /// `:SXRr`, the owner's candidates told what its reply says.
    fn write_ra(&mut self, rho: Rate) -> Result<(), Failure> {
        match self.write(WriteFrame::RateRa(rho)) {
            Ok(_) => {
                self.rate.wrote_ra(rho, Taken::Yes);
                Ok(())
            }
            Err(f) => {
                self.rate.wrote_ra(rho, Taken::Unknown);
                Err(f)
            }
        }
    }

    /// `:SXRd`, and its reply: `1`, or `0` when the board compensates the RA alone.
    fn write_dec(&mut self, delta: Rate) -> Result<u8, Failure> {
        match self.write(WriteFrame::RateDec(delta)) {
            Ok(reply) => {
                let taken = if reply == b'1' { Taken::Yes } else { Taken::No };
                self.rate.wrote_dec(delta, taken);
                Ok(reply)
            }
            Err(f) => {
                self.rate.wrote_dec(delta, Taken::Unknown);
                Err(f)
            }
        }
    }

    /// A `:GXAS#` of the operation, its owner not judged yet (the keeper is busy).
    fn read_back(&mut self) -> Result<(Readback, MountStatus), Failure> {
        let reply = self.exchange(Frame::Gxas)?;
        Ok(self.take_reading(&reply))
    }

    /// A reading younger than `‹fraîcheur›`: the last one, or a new one.
    fn fresh_reading(&mut self) -> Result<(Readback, MountStatus), Failure> {
        let now = self.now();
        if let Some((reading, at, status)) = &self.mount
            && now.saturating_sub(*at) <= self.cfg.freshness
        {
            let readback = Readback {
                reading: *reading,
                at_ns: ns(*at),
            };
            return Ok((readback, status.clone()));
        }
        let reply = self.exchange(Frame::Gxas)?;
        Ok(self.take_reading(&reply))
    }

    // --- every reading ------------------------------------------------------------------------

    /// Called on every valid `:GXAS#` (`take_reading`): bytes 68 and 76 noted; outside the
    /// opening and the liaison's own writing, their owner judged, the mark removed when no offset
    /// of Cyclops is read, and a change said.
    pub(super) fn rate_reading(&mut self, rb: Readback, s: &MountStatus) {
        if self.opening || self.rate.busy {
            self.rate.note(rb, s);
            return;
        }
        let (before, owner) = self.rate.observe(rb, s);
        if before == Some(RateOwner::Cyclops) && owner != RateOwner::Cyclops {
            let mut body = json!({ "owner": owner, "readback": readback(rb, s) });
            if let Some(frame) = &self.relaying {
                body["handset_gesture"] = json!(frame);
            }
            self.emit(event::RATE_OFFSET_CHANGED, body);
        }
    }

    // --- the operations -----------------------------------------------------------------------

    fn line_refusal(&self, failure: &Failure) -> Refusal {
        self.refusal(failure)
    }

    /// `mount.set_rate_offset` (CT § 6.4, « Poser »).
    pub(super) fn set_rate_offset(
        &mut self,
        request: &Request,
    ) -> Result<(Value, Readback), Refusal> {
        // 0. The guards, nothing on the line: the arguments (checked before the queue too), the
        //    session, the hypotheses H4 to H6 (CT § 6.1). Not H3: the mount type blocks nothing.
        let requested = ops::rates(&request.args)?;
        if !self.in_session {
            return Err(Refusal {
                reason: self.session_reason(),
                detail: "no session on the line".into(),
            });
        }
        let h = &self.hypotheses;
        let broken: Vec<String> = [("H4", &h.h4), ("H5", &h.h5), ("H6", &h.h6)]
            .into_iter()
            .filter_map(|(name, check)| match check {
                cyclops_messages::liaison::Check::Broken { detail } => {
                    Some(format!("{name}: {detail}"))
                }
                _ => None,
            })
            .collect();
        if !broken.is_empty() {
            return Err(Refusal {
                reason: Reason::HypothesisBroken,
                detail: format!(
                    "no writing under a broken hypothesis (CT § 6.1): {}",
                    broken.join("; ")
                ),
            });
        }
        let rho = Rate::canonical(requested.ra_rate).expect("checked finite");
        let delta = Rate::signed_dec(requested.dec_rate).expect("checked finite");
        let posed = Rates {
            ra_rate: rho.value(),
            dec_rate: delta.value(),
        };
        let owner_before = self.rate.owner();

        // 1. The mark, before the first frame; the lease renewed (step 4).
        let now = self.now();
        self.rate.pose(
            RatePose {
                id: request.id,
                requested,
                posed,
                at_ns: ns(now),
            },
            now + self.cfg.lease,
        );

        // 2. :SXRr, :SXRd; :SXRd answered 0, ρ back to zero at once.
        self.rate.busy = true;
        let frames = (|| -> Result<u8, Failure> {
            self.write_ra(rho)?;
            let dec_reply = self.write_dec(delta)?;
            if dec_reply == b'0' {
                self.write_ra(Rate::ZERO)?;
            }
            Ok(dec_reply)
        })();
        let dec_reply = match frames {
            Ok(reply) => reply,
            Err(f) => {
                self.rate.busy = false;
                return Err(self.line_refusal(&f));
            }
        };

        // 3. :GXAS#, the judgement.
        let read = self.read_back();
        self.rate.busy = false;
        let (rb, status) = read.map_err(|f| self.line_refusal(&f))?;
        let (_, owner) = self.rate.observe(rb, &status);
        let matches = status.rate_ra.to_bits() == ra_readback(rho)
            && status.rate_dec.to_bits() == delta.bits();
        if owner_before != Some(RateOwner::Cyclops) {
            self.emit(
                event::RATE_OFFSET_SET,
                json!({
                    "id": request.id, "requested": requested, "posed": posed,
                    "readback": readback(rb, &status), "owner": owner,
                }),
            );
        }
        let result = RateOffset {
            requested: Some(requested),
            posed: Some(posed),
            sent: true,
            ra_rate: status.rate_ra,
            dec_rate: status.rate_dec,
            matches: Some(matches),
            dec_reply: Some(String::from(dec_reply as char)),
            tracking: status.tracking,
            mode: status.tracking_mode,
            owner,
            lease_ns: self.rate.lease_left(self.now()).map(ns),
            judged_on: rb,
        };
        Ok((serde_json::to_value(result).expect("a result encodes"), rb))
    }

    /// `mount.cancel_rate_offset` (CT § 6.4, « Annuler »).
    pub(super) fn cancel_rate_offset(
        &mut self,
        request: &Request,
    ) -> Result<(Value, Readback), Refusal> {
        if !self.in_session {
            return Err(Refusal {
                reason: self.session_reason(),
                detail: "no session on the line".into(),
            });
        }
        // The request closes the lease, whatever the board holds.
        self.rate.close_lease();
        // 1. The owner, on a fresh reading.
        let (rb, status) = self.fresh_reading().map_err(|f| self.line_refusal(&f))?;
        if self.rate.owner_of(&status) != RateOwner::Cyclops {
            // Nothing of Cyclops's: nothing goes (never another client's offset, S76).
            let result = RateOffset {
                requested: None,
                posed: None,
                sent: false,
                ra_rate: status.rate_ra,
                dec_rate: status.rate_dec,
                matches: None,
                dec_reply: None,
                tracking: status.tracking,
                mode: status.tracking_mode,
                owner: self.rate.owner_of(&status),
                lease_ns: None,
                judged_on: rb,
            };
            return Ok((serde_json::to_value(result).expect("a result encodes"), rb));
        }
        // 2. and 3.
        let (rb, status, dec_reply) = self
            .cancel_frames(Cause::Request, Some(request.id), readback(rb, &status))
            .map_err(|f| self.line_refusal(&f))?;
        let result = RateOffset {
            requested: None,
            posed: Some(Rates {
                ra_rate: 0.0,
                dec_rate: 0.0,
            }),
            sent: true,
            ra_rate: status.rate_ra,
            dec_rate: status.rate_dec,
            matches: Some(zero(&status)),
            dec_reply: Some(String::from(dec_reply as char)),
            tracking: status.tracking,
            mode: status.tracking_mode,
            owner: self.rate.owner_of(&status),
            lease_ns: None,
            judged_on: rb,
        };
        Ok((serde_json::to_value(result).expect("a result encodes"), rb))
    }

    /// « Annuler », steps 2 and 3: `:SXRr` and `:SXRd` at zero, `:GXAS#`; the cancellation said,
    /// with the reading it was decided on (`before`).
    fn cancel_frames(
        &mut self,
        cause: Cause,
        id: Option<u64>,
        before: RateReadback,
    ) -> Result<(Readback, MountStatus, u8), Failure> {
        self.rate.busy = true;
        let done = (|| -> Result<(Readback, MountStatus, u8), Failure> {
            self.write_ra(Rate::ZERO)?;
            let dec_reply = self.write_dec(Rate::ZERO)?;
            let (rb, status) = self.read_back()?;
            Ok((rb, status, dec_reply))
        })();
        self.rate.busy = false;
        let (rb, status, dec_reply) = done?;
        self.rate.observe(rb, &status);
        let mut body = json!({
            "cause": cause.name(), "before": before, "readback": readback(rb, &status),
            "match": zero(&status),
        });
        if let Some(id) = id {
            body["id"] = json!(id);
        }
        self.emit(event::RATE_OFFSET_CANCELLED, body);
        Ok((rb, status, dec_reply))
    }

    // --- what the liaison does by itself ------------------------------------------------------

    /// The lease ended, without a pose since `‹bail décalage›` (S83, S84): the liaison cancels the
    /// rate offset if it is read its own. A failed exchange leaves the lease due: the next turn
    /// tries again, or the session is lost and the opening cancels by the mark.
    pub(super) fn rate_lease_ended(&mut self) {
        let Ok((rb, status)) = self.fresh_reading() else {
            return;
        };
        if self.rate.owner_of(&status) != RateOwner::Cyclops {
            self.rate.close_lease();
            return;
        }
        if self
            .cancel_frames(Cause::Lease, None, readback(rb, &status))
            .is_ok()
        {
            self.rate.close_lease();
        }
    }

    /// The cancellation due, tried again (CT § 6.4, « À l'ouverture »): not judged again by step
    /// 1 of « Annuler » — the cause that opened it stands for the owner.
    pub(super) fn rate_cancel_due(&mut self) {
        let Some(cause) = self.rate.cancel_due() else {
            return;
        };
        let before = match self.rate.last_readback() {
            Some(before) => before.clone(),
            None => match self.fresh_reading() {
                Ok((rb, s)) => readback(rb, &s),
                Err(_) => return,
            },
        };
        self.cancel_owed(Cause::of(cause), before);
    }

    /// A cancellation of the opening, or of its obligation: `:SXRr` and `:SXRd` at zero, `:GXAS#`.
    /// Ended without zero read, it stays due, tried again `‹période de reprise›` after this one
    /// ended at the earliest — so two attempts' frames are at least that far apart; its first
    /// failure is said.
    fn cancel_owed(&mut self, cause: Cause, before: RateReadback) {
        let owed = cause.owed().expect("a cancellation of the opening");
        let started = self.now();
        self.rate.cancel_begins(owed, started);
        let failure = match self.cancel_frames(cause, None, before.clone()) {
            // Zero read: the obligation ended with the readback (`observe`).
            Ok((_, status, _)) if zero(&status) => return,
            Ok((_, status, _)) => format!(
                "the readback is not zero: byte 68 {}, byte 76 {}",
                hex(status.rate_ra.to_bits()),
                hex(status.rate_dec.to_bits())
            ),
            Err(failure) => failure.describe(),
        };
        let cause = self.rate.cancel_due().unwrap_or(owed);
        let next = self.now() + self.cfg.retry;
        if self.rate.cancel_failed(failure.clone(), next, &before) {
            self.emit(
                event::RATE_OFFSET_CANCEL_DUE,
                json!({ "cause": cause, "before": before, "failure": failure }),
            );
        }
    }

    /// At the opening, after D5 (CT § 6.4, « À l'ouverture »): bytes 68 and 76 of the opening's
    /// `:GXAS#`.
    pub(super) fn rate_at_opening(&mut self, first: bool, rb: Readback, s: &MountStatus) {
        let cause = if zero(s) {
            None
        } else if let Some(due) = self.rate.cancel_due() {
            // A cancellation due, its session lost: under the cause that opened it, whatever the
            // mark (it may not have been written).
            Some(Cause::of(due))
        } else if self.rate.mark() {
            // Any rate offset read is Cyclops's — the value of a residue without its comma
            // included (S81), and another client's posed while the session was down (R14) — and
            // cancelled, always, even this liaison's last pose, its lease running (S88)
            // [architect, 2026-10-18].
            Some(Cause::Mark)
        } else if first && signed(s.rate_dec.to_bits()) {
            // The Pi restarted, `/run` lost: the signature says Cyclops's (S86; R12).
            Some(Cause::Signature)
        } else {
            None
        };
        match cause {
            Some(cause) => {
                // The mark or the signature stands for the owner (« Annuler », without step 1);
                // a cancellation that fails stays due.
                self.rate.close_lease();
                self.cancel_owed(cause, readback(rb, s));
            }
            None => {
                let mark = self.rate.mark() || self.rate.cancel_due().is_some();
                // The owner judged: zero or another client's, the mark goes.
                let (before, owner) = self.rate.observe(rb, s);
                if mark && zero(s) {
                    // Zero read with the mark: the board restarted (S87), or a residue cut in its
                    // digits read zero (S79). Nothing to cancel.
                    self.rate.close_lease();
                    if before == Some(RateOwner::Cyclops) {
                        self.emit(
                            event::RATE_OFFSET_CHANGED,
                            json!({ "owner": owner, "readback": readback(rb, s) }),
                        );
                    }
                } else if owner == RateOwner::Other {
                    // Another client's, left (S86).
                    self.emit(
                        event::RATE_OFFSET_FOUND,
                        json!({ "readback": readback(rb, s) }),
                    );
                }
            }
        }
    }
}
