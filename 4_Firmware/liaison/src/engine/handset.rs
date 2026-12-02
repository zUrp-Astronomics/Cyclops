// SOURCE: cyclops — 4_Firmware/liaison/src/engine/handset.rs, the relay of the hand controller and the lane's stop line
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! **The relay of the hand controller** (1c), inside the liaison's loop (CT § 0, « le relais de la
//! raquette portée » ; `7_Docs/contrat-socket-liaison.md` § 10), and **the stop line of the user's
//! lane** (CT § 13.1, `move stop`), which the liaison emits itself for propositions 10 and 11.
//!
//! - A whole frame of the hand controller goes into **the queue of the operations** (garde
//!   « sérialisation »): it passes between two operations, never in the middle, in session or not;
//!   its wait is measured and published (`relay.wait`).
//! - **The guards** of CT § 0, taken from #82's relay: the frames stopped (`:SB…#` answered `0`,
//!   `:U#`, more than 27 bytes: not sent); the lost reply (the next exchange begins with `:GXAS#`,
//!   D4); the board's restart (`:GVP#` checked after a frame that restarts it, the session lost if
//!   it does not answer); the settings (settings, site, model read again before the next
//!   publication); the `:AA#` session, which suspends the pointing's syncs.
//! - **Proposition 3**: `:MS#`, `:MA#`, `:MU#` pass only after a `:GXAS#` that shows no goto;
//!   otherwise the hand controller gets `5`, the board's own reply to a goto during a goto, without
//!   its effects.
//! - **The gestures** (CT § 13.2), each read back with a `:GXAS#` and published as a numbered event
//!   with its class; the state `handset`.
//! - **The stop line**: `:Q<d>#`, the guiding read back at 0 within `‹délai freinage›`, sent again
//!   at most `‹N arrêts›` times in all, then `:Q#` if no goto is read — **never `:Q#` on a goto
//!   read** (constat 27). It does not hold the line between its frames: the readings it waits for
//!   are the loop's, and the hand controller's frames pass meanwhile.

use std::time::Duration;

use cyclops_messages::Readback;
use cyclops_messages::liaison::{GestureClass, GestureReadback, HandsetGoto, MountStatus, event};
use serde_json::{Value, json};

use super::{Expect, Liaison, Out, Work, escaped, ns};
use crate::frame::Frame;
use crate::gesture::{self, Gesture, Kind};
use crate::lane::{Direction, LaneFrame};
use crate::lx200::{ReplyForm, reply_form};
use crate::relay::{Cause, RelayEvent};
use crate::time::SystemClock;
use crate::wire::Wire;

/// The longest frame the board takes (CT § 2.1 ; § 8).
pub const MAX_FRAME: usize = 27;

/// The longest reply the relay reads, `#` included: the longest of the table is `:FA#`'s 256.
const MAX_RELAYED_REPLY: usize = 1024;

/// The stop line under way.
#[derive(Debug)]
pub(super) struct StopLine {
    cause: &'static str,
    directions: Vec<Direction>,
    /// Rounds of `:Q<d>#` sent.
    rounds: u32,
    /// `:Q#` sent.
    stop_all: bool,
    frames: Vec<&'static str>,
    /// When the guiding should have been read back at 0.
    pub(super) deadline: Duration,
}

/// A release of the hand controller (`:Q<d>#`, or `:Q#` on a move), waiting for the guiding read
/// back at 0.
#[derive(Debug)]
pub(super) struct Release {
    frame: String,
    directions: Vec<String>,
    pub(super) deadline: Duration,
}

fn has_goto(s: &MountStatus) -> bool {
    s.slewing || s.goto_state != 0
}

impl<W: Wire, C: SystemClock> Liaison<W, C> {
    // --- the listening point ------------------------------------------------------------------

    /// Accepts, reads and writes the relay's connection; queues its whole frames, no more than
    /// the queue has room for (`relay_pending`, whatever their connection). Never waits.
    pub(super) fn serve_relay(&mut self) {
        let mut queued = self.relayed_queued();
        let room = self.cfg.relay_pending.saturating_sub(queued);
        let Some(relay) = self.relay.as_mut() else {
            return;
        };
        for e in relay.poll(room) {
            match e {
                RelayEvent::Connected {
                    connection,
                    peer,
                    nodelay_error,
                } => {
                    self.relay_stats.connections += 1;
                    if let Some(e) = &nodelay_error {
                        self.relay_stats.nodelay_failures += 1;
                        self.relay_stats.nodelay_error = Some(e.clone());
                    }
                    self.handset.connected = true;
                    self.handset.identified = false;
                    self.ident = [false; 5];
                    self.ident_product = false;
                    self.emit(
                        event::HANDSET_CONNECTED,
                        json!({ "connection": connection, "peer": peer, "nodelay_error": nodelay_error }),
                    );
                }
                RelayEvent::Refused { peer, count } => {
                    // Said with the others of its burst (`say_bounds`).
                    self.relay_stats.refused += count;
                    let before = self.relay_refused.take().map_or(0, |(_, n)| n);
                    self.relay_refused = Some((peer, before + count));
                }
                RelayEvent::Frame { connection, frame } => {
                    let queued_at = self.now();
                    self.queue.push_back(Work::Relayed {
                        connection,
                        frame,
                        queued_at,
                    });
                    queued += 1;
                    let peak = &mut self.relay_stats.queued_peak;
                    *peak = (*peak).max(u32::try_from(queued).unwrap_or(u32::MAX));
                }
                RelayEvent::Gone {
                    connection,
                    partial,
                    cause,
                } => {
                    if cause == Cause::NotReading {
                        self.relay_stats.closed_not_reading += 1;
                    }
                    self.handset.connected = false;
                    self.handset.identified = false;
                    self.emit(
                        event::HANDSET_DISCONNECTED,
                        json!({
                            "connection": connection, "partial": escaped(&partial),
                            "moving": self.handset.moving, "cause": cause.name(),
                        }),
                    );
                    // A stop line already waiting after the last frame queued stops the same
                    // move: one is enough, and the queue stays bounded by its frames.
                    let waiting = self
                        .queue
                        .iter()
                        .rev()
                        .find(|w| matches!(w, Work::Relayed { .. } | Work::HandsetGone));
                    if !matches!(waiting, Some(Work::HandsetGone)) {
                        self.queue.push_back(Work::HandsetGone);
                    }
                }
            }
        }
    }

    fn relay_reply(&mut self, connection: u64, bytes: &[u8]) {
        if let Some(relay) = self.relay.as_mut() {
            relay.reply(connection, bytes);
        }
    }

    /// The delay of a relayed frame's reply: `‹délai(c)›`, doubled for a reading `:G…#` as
    /// TeenAstro's relay and #82's do, `‹délai(:GXAS#)›` for `:GXAS#`, and the 2 s of `:A<n>#` and
    /// `:AW#` (degradation § 3.2).
    fn relay_delay(&self, frame: &[u8]) -> Duration {
        if frame == b":GXAS#" {
            self.cfg.delay_gxas.max(self.cfg.delay * 2)
        } else if frame.starts_with(b":G") {
            self.cfg.delay * 2
        } else if matches!(frame, [b':', b'A', b'0'..=b'9', b'#'] | b":AW#") {
            self.cfg.delay_max
        } else {
            self.cfg.delay
        }
    }

    // --- a relayed frame ----------------------------------------------------------------------

    /// Serves one whole frame of the hand controller: the guards, the exchange, what follows.
    pub(super) fn run_relayed(&mut self, connection: u64, frame: Vec<u8>, queued_at: Duration) {
        let waited = self.now().saturating_sub(queued_at);
        let w = &mut self.relay_stats.wait;
        w.served += 1;
        w.last_wait_ns = Some(ns(waited));
        w.max_wait_ns = w.max_wait_ns.max(ns(waited));
        w.total_wait_ns += ns(waited);
        let text = escaped(&frame);

        // The frames stopped (CT § 0 ; § 8): not sent.
        let stop: Option<(&str, &[u8])> = if frame.len() > MAX_FRAME {
            Some((
                "longer than 27 bytes: the board would write past its frame buffer (CT § 2.1)",
                b"",
            ))
        } else if frame.starts_with(b":SB") {
            Some((
                ":SBn# changes the rate of the hand-controller line, and would cut the liaison off the board",
                b"0",
            ))
        } else if frame == b":U#" {
            Some((
                ":U# toggles the precision of the formats for every client of the board",
                b"",
            ))
        } else {
            None
        };
        if let Some((why, reply)) = stop {
            self.relay_stats.stopped += 1;
            if !reply.is_empty() {
                self.relay_reply(connection, reply);
            }
            self.emit(
                event::RELAY_STOPPED,
                json!({ "frame": text, "why": why, "reply": escaped(reply) }),
            );
            return;
        }

        // Proposition 3: no goto passed while a goto is read.
        if gesture::is_goto(&frame) {
            match self.exchange(Frame::Gxas) {
                Ok(reply) => {
                    let (readback, status) = self.take_reading(&reply);
                    if has_goto(&status) {
                        self.relay_stats.answered_by_liaison += 1;
                        self.relay_reply(connection, b"5");
                        let g = gesture::classify(&frame).expect("a goto is a gesture");
                        let rb = GestureReadback::of(readback.reading, readback.at_ns, &status);
                        self.record_goto(g, &text, "5", false, false, Some(rb.clone()));
                        self.emit_gesture(
                            g,
                            GestureClass::Relayed,
                            &text,
                            "5",
                            false,
                            Some(false),
                            Some(rb),
                            json!({ "proposition": 3, "detail": "a goto is under way: not sent, answered 5 as the board would, without its effects" }),
                        );
                        return;
                    }
                }
                Err(_) => {
                    self.relay_stats.stopped += 1;
                    self.emit(
                        event::RELAY_STOPPED,
                        json!({ "frame": text, "why": "the state could not be read before a goto (proposition 3): not sent", "reply": "" }),
                    );
                    return;
                }
            }
        }

        // The exchange, the reply in the form of TeenAstro's table.
        let form = reply_form(&frame);
        let out = Out {
            bytes: frame.clone(),
            text: text.clone(),
            expect: match form {
                ReplyForm::No | ReplyForm::Invalid => Expect::Nothing,
                ReplyForm::Short | ReplyForm::ShortBool => Expect::One,
                ReplyForm::Long => Expect::Hash {
                    max: MAX_RELAYED_REPLY,
                    check: None,
                },
            },
            delay: self.relay_delay(&frame),
            source: "relay",
            gxas: false,
        };
        self.relay_stats.frames += 1;
        let reply = match self.exchange_out(&out) {
            Ok(reply) => {
                if !reply.is_empty() {
                    self.relay_reply(connection, &reply);
                }
                Some(reply)
            }
            Err(_) => {
                // The lost reply (CT § 0): D4 is set; the hand controller gets nothing, as from a
                // board that did not answer.
                if !matches!(out.expect, Expect::Nothing) {
                    self.relay_stats.lost_replies += 1;
                }
                None
            }
        };
        self.after_relayed(&frame, &text, reply.as_deref());
    }

    /// What follows a relayed frame: what the liaison reads of it, and the guards after it.
    fn after_relayed(&mut self, frame: &[u8], text: &str, reply: Option<&[u8]>) {
        let r = reply.unwrap_or_default();

        // The identification (degradation S58).
        if let Some(i) = gesture::identification(frame) {
            if i == 0 {
                self.ident = [false; 5];
                self.ident_product = r == b"TeenAstro#";
            }
            self.ident[i] = reply.is_some_and(|r| !r.is_empty());
            if self.ident.iter().all(|x| *x) && self.ident_product {
                self.handset.identified = true;
            }
        }

        // The time set by hand (proposition 1; the socket's contract, § 8).
        if r == b"1"
            && let Some(setting) = gesture::time_setting(frame)
        {
            self.relayed_time_setting(setting);
        }

        // The board's restart (CT § 0): :GVP# must answer, or the session is lost.
        if gesture::restarts_board(frame) && self.in_session {
            if self.exchange(Frame::Gvp).is_err() && self.in_session {
                self.lose_session(&format!(
                    "{text} was relayed, a frame that restarts the board, and :GVP# no longer answers"
                ));
            }
            if !self.in_session {
                self.emit_gesture(
                    gesture::classify(frame).expect("a restart is a gesture"),
                    GestureClass::Relayed,
                    text,
                    &escaped(r),
                    true,
                    None,
                    None,
                    json!({ "detail": "the board restarts: the session lost, opened again when it answers, everything read again" }),
                );
                return;
            }
        }

        // The suspensions of the pointing's syncs: the :AA# session (CT § 0), the pier side
        // (proposition 9).
        if frame == b":AA#" && r == b"1" {
            if !self.handset.aa_session {
                self.handset.aa_session = true;
                self.aa_ref_seen = false;
                self.emit(
                    event::SYNCS_SUSPENDED,
                    json!({ "cause": "aa_session", "frame": text }),
                );
            }
        } else if matches!(frame, b":AB#" | b":AC#") && r == b"1" && self.handset.aa_session {
            self.handset.aa_session = false;
            self.emit(
                event::SYNCS_RELEASED,
                json!({ "cause": "aa_session", "by": text }),
            );
        }
        if matches!(frame, b":SmE#" | b":SmW#") && r == b"1" {
            let side = String::from(frame[3] as char);
            let was = self.handset.pier_side_request.replace(side);
            if was.is_none() {
                self.emit(
                    event::SYNCS_SUSPENDED,
                    json!({ "cause": "pier_side", "frame": text }),
                );
            }
        } else if self.handset.pier_side_request.is_some()
            && ((frame == b":SmN#" && r == b"1") || gesture::consumes_pier_side(frame, r))
        {
            self.handset.pier_side_request = None;
            self.emit(
                event::SYNCS_RELEASED,
                json!({ "cause": "pier_side", "by": text }),
            );
        }

        // The gesture, read back.
        if let Some(g) = gesture::classify(frame) {
            self.gesture(g, frame, text, reply);
        }

        // The settings (CT § 0): read again before the next publication.
        let (settings, model) = gesture::rereads(frame);
        if self.in_session && settings {
            let _ = crate::ops::settings(self);
            let _ = crate::ops::site(self);
        }
        if self.in_session && model {
            let _ = crate::ops::model(self);
        }
        // `:GXCS#`, the microsteps and the configuration (MeS § 3.3), after a frame that may change
        // a point of the commissioning or the configuration; the next `:GXAS#` carries the
        // tracking compensation.
        if self.in_session && gesture::may_change_commissioning(frame) {
            let _ = crate::ops::commissioning(
                self,
                cyclops_messages::liaison::ReadCause::Relay,
                crate::ops::Scope::Configuration,
            );
        }
    }

    /// A `:GXAS#` after a gesture: what it established.
    fn gesture_readback(&mut self) -> Option<GestureReadback> {
        if !self.in_session {
            return None;
        }
        let reply = self.exchange(Frame::Gxas).ok()?;
        let (readback, status) = self.take_reading(&reply);
        Some(GestureReadback::of(
            readback.reading,
            readback.at_ns,
            &status,
        ))
    }

    fn gesture(&mut self, g: Gesture, frame: &[u8], text: &str, reply: Option<&[u8]>) {
        let r = reply.unwrap_or_default();
        let reply_text = escaped(r);
        match g.kind {
            Kind::MoveStart(d) => {
                self.set_moving(d);
                if self.stop_line.is_some() {
                    self.finish_stop_line("superseded", false, None);
                }
                let rb = self.gesture_readback();
                self.emit_gesture(
                    g,
                    GestureClass::Nothing,
                    text,
                    &reply_text,
                    true,
                    None,
                    rb,
                    json!({ "phase": "start", "direction": d.letter() }),
                );
            }
            Kind::MoveStop(d) => {
                let was = self.handset.moving.clone();
                self.handset.moving.retain(|m| {
                    Direction::from_letter(m.as_bytes()[0]).map(Direction::axis) != Some(d.axis())
                });
                self.release = Some(Release {
                    frame: text.to_string(),
                    directions: was,
                    deadline: self.now() + self.cfg.brake,
                });
            }
            Kind::StopAll => {
                let goto_before = self.mount.as_ref().is_some_and(|(_, _, s)| has_goto(s));
                let was = std::mem::take(&mut self.handset.moving);
                if !was.is_empty() {
                    self.release = Some(Release {
                        frame: text.to_string(),
                        directions: was,
                        deadline: self.now() + self.cfg.brake,
                    });
                }
                let rb = self.gesture_readback();
                let (class, detail) = if goto_before {
                    (
                        GestureClass::Drop,
                        "a goto under way was stopped: the user took the hand back (proposition 7)",
                    )
                } else {
                    (GestureClass::Nothing, "no goto was under way")
                };
                self.emit_gesture(
                    g,
                    class,
                    text,
                    &reply_text,
                    true,
                    None,
                    rb,
                    json!({ "detail": detail, "goto_before": goto_before }),
                );
            }
            Kind::GotoSky | Kind::GotoElsewhere => {
                let accepted = r == b"0";
                let rb = self.gesture_readback();
                let in_alignment = self.handset.aa_session
                    || rb.as_ref().is_some_and(|rb| rb.alignment_phase != 0);
                let (class, detail) = match (g.kind, accepted) {
                    (_, false) => (
                        GestureClass::Relayed,
                        "refused: the tube did not move, Cyclops keeps its target",
                    ),
                    (Kind::GotoSky, true) if in_alignment => (
                        GestureClass::Relayed,
                        "a goto of the hand controller's alignment session: not a target (proposition 6)",
                    ),
                    (Kind::GotoSky, true) => (
                        GestureClass::Target,
                        "the target read back is the target of Cyclops",
                    ),
                    _ => (
                        GestureClass::Drop,
                        "the tube goes elsewhere: Cyclops lets go of its target",
                    ),
                };
                self.record_goto(g, text, &reply_text, true, accepted, rb.clone());
                self.emit_gesture(
                    g,
                    class,
                    text,
                    &reply_text,
                    true,
                    Some(accepted),
                    rb,
                    json!({ "detail": detail }),
                );
            }
            Kind::DropOnAccept | Kind::AlignmentOpen => {
                let accepted = r == b"1";
                let rb = self.gesture_readback();
                let class = if accepted {
                    GestureClass::Drop
                } else {
                    GestureClass::Relayed
                };
                self.emit_gesture(
                    g,
                    class,
                    text,
                    &reply_text,
                    true,
                    Some(accepted),
                    rb,
                    json!({}),
                );
            }
            Kind::Nothing | Kind::Relayed => {
                let accepted = match reply_form(frame) {
                    _ if reply.is_none() => None,
                    ReplyForm::Short | ReplyForm::ShortBool => Some(r != b"0"),
                    ReplyForm::Long => Some(r == b"N/A#"),
                    _ => None,
                };
                let rb = self.gesture_readback();
                let class = if g.kind == Kind::Nothing {
                    GestureClass::Nothing
                } else {
                    GestureClass::Relayed
                };
                self.emit_gesture(g, class, text, &reply_text, true, accepted, rb, json!({}));
            }
        }
    }

    fn set_moving(&mut self, d: Direction) {
        self.handset.moving.retain(|m| {
            Direction::from_letter(m.as_bytes()[0]).map(Direction::axis) != Some(d.axis())
        });
        self.handset.moving.push(d.letter().to_string());
    }

    fn record_goto(
        &mut self,
        g: Gesture,
        frame: &str,
        reply: &str,
        sent: bool,
        accepted: bool,
        readback: Option<GestureReadback>,
    ) {
        self.handset.last_goto = Some(HandsetGoto {
            gesture: g.name.to_string(),
            frame: frame.to_string(),
            reply: reply.to_string(),
            sent,
            accepted,
            at_ns: ns(self.now()),
            readback,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_gesture(
        &mut self,
        g: Gesture,
        class: GestureClass,
        frame: &str,
        reply: &str,
        sent: bool,
        accepted: Option<bool>,
        readback: Option<GestureReadback>,
        more: Value,
    ) {
        let mut body = json!({
            "gesture": g.name,
            "class": class,
            "frame": frame,
            "reply": reply,
            "sent": sent,
            "accepted": accepted,
            "readback": readback,
        });
        if let Some(p) = g.proposition {
            body["proposition"] = json!(p);
        }
        if let (Some(body), Value::Object(more)) = (body.as_object_mut(), more) {
            body.extend(more);
        }
        self.emit(event::HANDSET_GESTURE, body);
    }

    // --- what each reading tells the relay ------------------------------------------------------

    /// Called on every valid `:GXAS#`.
    pub(super) fn observe_for_the_relay(&mut self, readback: Readback, s: &MountStatus) {
        // The :AA# session closed by its two syncs: byte 99 back to 0, the model valid (CT § 0).
        if self.handset.aa_session {
            if s.alignment_refs >= 1 {
                self.aa_ref_seen = true;
            } else if self.aa_ref_seen && s.aligned {
                self.handset.aa_session = false;
                self.emit(
                    event::SYNCS_RELEASED,
                    json!({ "cause": "aa_session", "by": "reading", "reading": readback.reading }),
                );
            }
        }
        if s.guiding.state != 0 {
            return;
        }
        // A release of the hand controller: the guiding read back at 0 (CT § 13.2).
        if let Some(release) = self.release.take() {
            let rb = GestureReadback::of(readback.reading, readback.at_ns, s);
            self.emit(
                event::HANDSET_GESTURE,
                json!({
                    "gesture": "move", "class": GestureClass::Reframe, "phase": "release",
                    "frame": release.frame, "directions": release.directions, "sent": true,
                    "stopped": true, "readback": rb,
                    "detail": "the guiding read back at 0: during a holding, the position read becomes the target held",
                }),
            );
        }
        // The stop line's aim.
        if self.stop_line.is_some() {
            let rb = GestureReadback::of(readback.reading, readback.at_ns, s);
            self.finish_stop_line("stopped", false, Some(rb));
        }
    }

    /// The release's guiding was not read back at 0 within `‹délai freinage›`.
    pub(super) fn release_unread(&mut self) {
        let Some(release) = self.release.take() else {
            return;
        };
        self.emit(
            event::HANDSET_GESTURE,
            json!({
                "gesture": "move", "class": GestureClass::Nothing, "phase": "release",
                "frame": release.frame, "directions": release.directions, "sent": true,
                "stopped": false,
                "detail": "the guiding not read back at 0 within ‹délai freinage›: no position to reframe on",
            }),
        );
    }

    pub(super) fn session_lost_for_the_relay(&mut self) {
        if self.stop_line.is_some() {
            self.finish_stop_line("interrupted", false, None);
        }
        self.release = None;
        self.orphan_check = None;
    }

    /// The board restarted: its `:AA#` session and its pier side request are gone with it.
    pub(super) fn board_restarted_for_the_relay(&mut self) {
        if self.handset.aa_session {
            self.handset.aa_session = false;
            self.emit(
                event::SYNCS_RELEASED,
                json!({ "cause": "aa_session", "by": "board_restarted" }),
            );
        }
        if self.handset.pier_side_request.take().is_some() {
            self.emit(
                event::SYNCS_RELEASED,
                json!({ "cause": "pier_side", "by": "board_restarted" }),
            );
        }
    }

    // --- the stop line (CT § 13.1 ; propositions 10 and 11) -------------------------------------

    /// The hand controller is gone: its move, if it left one, is stopped (proposition 10).
    pub(super) fn handset_gone(&mut self) {
        let moving = std::mem::take(&mut self.handset.moving);
        if moving.is_empty() {
            return;
        }
        let directions = moving
            .iter()
            .filter_map(|m| Direction::from_letter(m.as_bytes()[0]))
            .collect();
        self.start_stop_line("handset_gone", directions);
    }

    /// Proposition 11: the guiding « buttons » read at the opening, read again a `‹période de
    /// reprise›` later; still there, and neither the relay nor the lane holding a move, it is
    /// stopped, and said.
    pub(super) fn check_orphan(&mut self) {
        self.orphan_check = None;
        let Ok(reply) = self.exchange(Frame::Gxas) else {
            return;
        };
        let (_, status) = self.take_reading(&reply);
        if status.guiding.state == crate::gxas::GUIDING_BUTTONS
            && self.handset.moving.is_empty()
            && self.stop_line.is_none()
        {
            self.start_stop_line("orphan_at_opening", Direction::ALL.to_vec());
        }
    }

    fn start_stop_line(&mut self, cause: &'static str, directions: Vec<Direction>) {
        if !self.in_session {
            // The line carries nothing (degradation S56): the opening will see the move
            // (proposition 11).
            self.emit(
                event::MOVE_STOP,
                json!({
                    "cause": cause, "directions": letters(&directions), "outcome": "no_session",
                    "frames": [], "goto_read": false,
                }),
            );
            return;
        }
        self.stop_line = Some(StopLine {
            cause,
            directions,
            rounds: 0,
            stop_all: false,
            frames: Vec::new(),
            deadline: self.now(),
        });
        self.send_stops();
    }

    fn send_lane(&mut self, frame: LaneFrame) {
        let out = Out {
            bytes: frame.bytes().to_vec(),
            text: frame.text().to_string(),
            expect: Expect::Nothing,
            delay: self.cfg.delay,
            source: "lane",
            gxas: false,
        };
        let _ = self.exchange_out(&out);
        if let Some(line) = self.stop_line.as_mut() {
            line.frames.push(frame.text());
        }
    }

    fn send_stops(&mut self) {
        let directions = match &self.stop_line {
            Some(line) => line.directions.clone(),
            None => return,
        };
        for d in directions {
            self.send_lane(LaneFrame::Stop(d));
        }
        let deadline = self.now() + self.cfg.brake;
        if let Some(line) = self.stop_line.as_mut() {
            line.rounds += 1;
            line.deadline = deadline;
        }
    }

    /// `‹délai freinage›` passed without the guiding read back at 0.
    pub(super) fn advance_stop_line(&mut self) {
        let Ok(reply) = self.exchange(Frame::Gxas) else {
            // The failure counts (D4); the next turn tries again, or the session is lost.
            let deadline = self.now() + self.cfg.poll;
            if let Some(line) = self.stop_line.as_mut() {
                line.deadline = deadline;
            }
            return;
        };
        let (readback, status) = self.take_reading(&reply);
        let Some(line) = self.stop_line.as_ref() else {
            return; // stopped: the reading finished it
        };
        let rb = GestureReadback::of(readback.reading, readback.at_ns, &status);
        if line.rounds < self.cfg.stops {
            self.send_stops();
        } else if !line.stop_all {
            if has_goto(&status) {
                // Never :Q# on a goto read (CT § 13.1 ; constat 27).
                self.finish_stop_line("not_stopped", true, Some(rb));
            } else {
                self.send_lane(LaneFrame::StopAll);
                let deadline = self.now() + self.cfg.brake;
                if let Some(line) = self.stop_line.as_mut() {
                    line.stop_all = true;
                    line.deadline = deadline;
                }
            }
        } else {
            self.finish_stop_line("not_stopped", false, Some(rb));
        }
    }

    fn finish_stop_line(
        &mut self,
        outcome: &str,
        goto_read: bool,
        readback: Option<GestureReadback>,
    ) {
        let Some(line) = self.stop_line.take() else {
            return;
        };
        self.emit(
            event::MOVE_STOP,
            json!({
                "cause": line.cause, "directions": letters(&line.directions), "outcome": outcome,
                "frames": line.frames, "rounds": line.rounds, "stop_all": line.stop_all,
                "goto_read": goto_read, "readback": readback,
            }),
        );
    }
}

fn letters(directions: &[Direction]) -> Vec<&'static str> {
    directions.iter().map(|d| d.letter()).collect()
}
