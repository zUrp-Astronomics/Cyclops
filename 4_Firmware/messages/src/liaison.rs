// SOURCE: cyclops — 4_Firmware/messages/src/liaison.rs, the liaison's vocabulary on its socket
// AUTHOR: engineer
// DATE: 2026-10-17 (the relay of the hand controller, its state and its events: 2026-10-17, #147; the rate offset, protocol 1.2: 2026-10-18, #163; the goto of a gesture readback tested: 2026-10-18, #183; H1, 1.6.11 or 1.6.12: 2026-10-18, #205, carried onto main 2026-10-21, #305; the mount type blocks nothing, its name and what is verified on it, protocol 1.3: 2026-10-21, #201; the setting of the system clock removed, protocol 2.0: 2026-10-21, #310)
// STATUS: active

//! The liaison's own vocabulary: the body of its [`crate::State`] ([`LiaisonState`]), the names of
//! its actions ([`action`]) and of its events ([`event`]), and the results of its operations. The
//! contract of its socket is `7_Docs/contrat-socket-liaison.md`; what each field means on the wire
//! of the board is `7_Docs/contrat-teenastro.md` (« CT »), cited field by field.
//!
//! Instants are on `CLOCK_BOOTTIME`, in nanoseconds (`…_ns`); the board's UTC is in seconds since
//! the Unix epoch.

use serde::{Deserialize, Serialize};

/// The publisher's name.
pub const PUBLISHER: &str = "liaison";

/// The liaison's operations (CT § 0, « La liaison du démon » ; Q1 of the architecture note): each is
/// executed by the liaison from its first frame to its last, serialised with everything else on
/// the line. Those of #142 are readings of the closed set of CT §§ 3 and 8. Their name carries
/// their intent: an operation that will re-align (« recaler ») will never be one that may send
/// `:A0,r<n>#` or `:AB#` (CT § 8, the guard of intent, held by the liaison).
pub mod action {
    /// `:GVP#`, `:GVN#`: the product and its version (H1). Result: [`super::Versions`].
    pub const IDENTIFY: &str = "mount.identify";
    /// A fresh `:GXAS#`, judged on that reading. Result: [`super::MountReading`].
    pub const READ_STATE: &str = "mount.read_state";
    /// `:Gtf#`, `:Ggf#`: the site. Result: [`super::Site`].
    pub const READ_SITE: &str = "mount.read_site";
    /// `:GXrg#`, `:GXrt#`, `:GXEO#`: what `:GXAS#` does not show of H5 and H6. Result:
    /// [`super::Settings`].
    pub const READ_SETTINGS: &str = "mount.read_settings";
    /// The check before a writing sequence, step 0 of the degradation's § 4.3: `:GVP#`, `:GVN#`,
    /// `:GXrg#`, `:GXrt#`, `:GXEO#`, `:Gtf#`, `:Ggf#` (CT D5). Result: [`super::CheckResult`].
    pub const CHECK: &str = "mount.check";
    /// `:GXAn#`, `:GXAr#`, `:GXAf#`: the alignment model, to judge it (CT § 4.17). Result:
    /// [`super::Model`].
    pub const READ_MODEL: &str = "mount.read_model";
    /// **The first operation that writes** (K4, protocol 1.2): poses the rate offset of the holding,
    /// ρ and δ (`args`: [`super::Rates`]), as `:SXRr,<hex16>#`, `:SXRd,<hex16>#` in canonical form,
    /// judged on the `:GXAS#` that follows (CT § 6.4, « Poser »). Renews the lease. Result:
    /// [`super::RateOffset`].
    pub const SET_RATE_OFFSET: &str = "mount.set_rate_offset";
    /// Cancels the rate offset, if the one read is Cyclops's (CT § 6.4, « Annuler »); closes the
    /// lease. No argument. Result: [`super::RateOffset`].
    pub const CANCEL_RATE_OFFSET: &str = "mount.cancel_rate_offset";
    /// **The reading of the commissioning** (protocol 2.1; `7_Docs/contrat-mise-en-service.md`
    /// § 4.7): `:GVb#`, `:GVB#`, `:GXCS#`, and the last `:GXAS#`; no argument; asked by any
    /// client, the command right does not cover a reading. It updates the state `commissioning`
    /// (cause `request`) and, since 2.2, the state `configuration`. Result:
    /// [`super::Commissioning`], without the operation.
    pub const READ_COMMISSIONING: &str = "mount.read_commissioning";
}

/// The kinds of the liaison's events, and what their body carries.
pub mod event {
    /// The session is open (D5 done). Body: `versions`, `attempt`.
    pub const SESSION_OPENED: &str = "session_opened";
    /// An opening failed. Body: `step`, `why`.
    pub const OPENING_FAILED: &str = "opening_failed";
    /// The session is lost: `‹N échecs›` failed exchanges in a row. Body: `failures`, `last`.
    pub const SESSION_LOST: &str = "session_lost";
    /// The board announces another product or version (H1). Body: `product`, `version`.
    pub const UNEXPECTED_VERSION: &str = "unexpected_version";
    /// The lone `#` of the opening made the board answer: the residue of a frame cut by a power
    /// failure of the Pi (CT § 2.6 ; degradation F6, S10). Body: `reply`, `class`, and what the
    /// readings after it show.
    pub const RESIDUE: &str = "residue";
    /// The board restarted: the session was lost, and the reopening shows the state of a board
    /// that restarted (degradation F4) where the last reading before did not. Body: `before`.
    pub const BOARD_RESTARTED: &str = "board_restarted";
    /// A hypothesis of the contract changed: broken, or holding again. Body: `hypothesis`,
    /// `check`.
    pub const HYPOTHESIS: &str = "hypothesis";
    /// An exchange failed (D4). Body: `frame`, `failure`, `bytes`.
    pub const EXCHANGE_FAILED: &str = "exchange_failed";
    /// Bytes nobody asked for (D1). Body: `bytes`.
    pub const UNEXPECTED_BYTES: &str = "unexpected_bytes";
    /// The origin of the time changed (CT H7). Body: `origin`, `established`, `kept`.
    pub const TIME_ORIGIN: &str = "time_origin";
    /// The liaison's main loop did not turn for longer than it should (degradation S34). Body:
    /// `gap_ns`.
    pub const LOOP_FROZE: &str = "loop_froze";
    /// An operation was refused. Body: `action`, `id`, `reason`, `detail`.
    pub const REFUSED: &str = "refused";
    /// An operation ended after its client left: it ran to its end all the same, and its response
    /// had nowhere to go. Body: `action`, `id`.
    pub const ORPHANED: &str = "orphaned";

    // --- the bounds of the socket's clients (protocol 2.4) ------------------------------------

    /// Connections to the socket beyond its ceiling of clients, each answered a `goodbye`
    /// (`over_limit`) and closed. Said at most once a second, for the refusals since the last time
    /// it was said: a burst of connections is not a burst of events. Body: `count` (the refusals
    /// this event says), `clients` (connected now), `max_clients` (the ceiling). Since 2.4.
    pub const CLIENT_REFUSED: &str = "client_refused";
    /// A client of the socket closed by the liaison because it does not read even what it asked
    /// for: an essential message (a response, a `gap`, a replayed event) no longer fits in its
    /// outbox (`7_Docs/contrat-socket-liaison.md` § 3.3). Body: `client` (its number for this
    /// run), `peer` (what its `hello` announced; `null` before it), `reason` (`over_limit`),
    /// `detail`, `goodbye` (whether the `goodbye` could still be written to it). Since 2.4.
    pub const CLIENT_CLOSED: &str = "client_closed";

    // --- the relay of the hand controller (1c) ---------------------------------------------

    /// The hand controller connected to the relay. Body: `connection` (its number for this run),
    /// `peer`; since 2.4, `nodelay_error`: `null` when `TCP_NODELAY` was set on its connection,
    /// else why it was not (its replies may then wait for a delayed acknowledgement, #82).
    pub const HANDSET_CONNECTED: &str = "handset_connected";
    /// A second connection to the relay, refused (closed): one at a time. Body: `peer` (the last
    /// one refused), `why`; since 2.4, `count`: the refusals this event says — it is said at most
    /// once a second, for the refusals since the last time.
    pub const HANDSET_REFUSED: &str = "handset_refused";
    /// The hand controller's connection closed. Body: `connection`, `partial` (the bytes of a frame
    /// it did not finish, which never reach the board), `moving` (the directions it had started and
    /// not stopped: the stop line follows, proposition 10); since 2.4, `cause`: `closed` (by the
    /// hand controller, or its connection failed), `not_reading` (closed by the liaison: its
    /// replies waiting went past the relay's bound, it does not read what it asked for).
    pub const HANDSET_DISCONNECTED: &str = "handset_disconnected";
    /// A frame of the hand controller stopped by the relay's guards (CT § 0, « trames
    /// arrêtées »). Body: `frame`, `why`, `reply` (what the hand controller got instead).
    pub const RELAY_STOPPED: &str = "relay_stopped";
    /// A gesture of the hand controller, classified by its effect on the tube (CT § 13.2), and what
    /// the reading after it established. Body: `gesture`, `class` ([`super::GestureClass`]),
    /// `frame`, `reply`, `sent` (false: answered by the liaison, not sent), `accepted`, `phase` (a
    /// move: `start`, `release`), `proposition` (the CT § 13.3 rule that applies), `detail`,
    /// `readback` ([`super::GestureReadback`]).
    pub const HANDSET_GESTURE: &str = "handset_gesture";
    /// The pointing's syncs are suspended (CT § 0, « séance `:AA#` » ; proposition 9). Body:
    /// `cause` (`aa_session`, `pier_side`), `frame`.
    pub const SYNCS_SUSPENDED: &str = "syncs_suspended";
    /// A suspension of the pointing's syncs ended. Body: `cause`, `by` (the frame relayed, or
    /// `reading`, or `board_restarted`).
    pub const SYNCS_RELEASED: &str = "syncs_released";
    /// The stop line of the user's lane ran, inside the liaison (CT § 13.1, `move stop`;
    /// propositions 10 and 11). Body: `cause` (`handset_gone`, `orphan_at_opening`),
    /// `directions`, `outcome` (`stopped`, `not_stopped`, `superseded`, `interrupted`,
    /// `no_session`), `frames` (what it sent), `goto_read` (a goto was read: never `:Q#`),
    /// `readback`.
    pub const MOVE_STOP: &str = "move_stop";

    // --- the rate offset (K4, protocol 1.2) --------------------------------------------------

    /// A `mount.set_rate_offset` ran while the owner read before it was not `cyclops`: a holding
    /// begins, or resumes. The poses that follow, about one a second, are not events. Body: `id`,
    /// `requested`, `posed`, `readback` ([`super::RateReadback`]), `owner`.
    pub const RATE_OFFSET_SET: &str = "rate_offset_set";
    /// A cancellation of Cyclops's rate offset, read back. Body: `cause` (`request`, `lease`,
    /// `mark`, `signature`), `id` (for `request`), `before` (the reading it was decided on),
    /// `readback`, `match` (the readback shows zero).
    pub const RATE_OFFSET_CANCELLED: &str = "rate_offset_cancelled";
    /// Cyclops's rate offset read cleared or replaced outside its own cancellations: the owner went
    /// from `cyclops` to `other` or `none`. Body: `owner`, `readback`, `handset_gesture` (the frame
    /// relayed that did it, if the reading followed one).
    pub const RATE_OFFSET_CHANGED: &str = "rate_offset_changed";
    /// At an opening, a non-zero rate offset without the mark nor the signature: another client's,
    /// left. Body: `readback`.
    pub const RATE_OFFSET_FOUND: &str = "rate_offset_found";
    /// The cancellation of the opening, by the mark or the signature, failed without a reading of
    /// zero (protocol 2.3): it stays due, the liaison tries it again at most once per `‹période de
    /// reprise›` until zero is read or a pose of Cyclops replaces it, and the state's
    /// `rate_offset.cancel_due` says it meanwhile. Said once, when the obligation begins. Body:
    /// `cause` (`mark`, `signature`), `before` (the reading it was decided on), `failure` (why the
    /// cancellation failed).
    pub const RATE_OFFSET_CANCEL_DUE: &str = "rate_offset_cancel_due";

    // --- the commissioning (protocol 2.1) ----------------------------------------------------

    /// A point of the commissioning changed its `status` on a reading, outside the operation
    /// (`7_Docs/contrat-mise-en-service.md` §§ 3.3, 4.4). Body: `point`, `before`, `after` (two
    /// [`super::PointStatus`]), `cause` ([`super::ReadCause`]), `done` (after the reading).
    pub const COMMISSIONING_READ: &str = "commissioning_read";

    // --- the configuration of the board (protocol 2.2) ---------------------------------------

    /// A reading of `:GXCS#` changed a value of the configuration of an axis
    /// ([`super::Configuration`]), its first reading in the session included: one event per axis
    /// that changed. Body: `axis` (`axis1`, `axis2`), `changes` (an object: for each variable that
    /// changed, `before` — `null` when the configuration was not read — and `after`, in the form
    /// the state publishes), `cause` ([`super::ReadCause`]), `read_at_ns`. A reading that changes
    /// nothing, or fails, says nothing; the loss of the session is `session_lost`.
    pub const CONFIGURATION_CHANGED: &str = "configuration_changed";
}

/// How the daemon reads a gesture of the hand controller, by its effect on the tube (CT § 13.2).
/// The liaison classifies and publishes; what the pointing does with it is points 3 and 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureClass {
    /// The tube goes to a target of the sky (a goto in RA/Dec, `:MU#`), accepted: **the target of
    /// Cyclops** is the target read back.
    Target,
    /// The tube goes elsewhere (a goto in alt-az, home, park, the spiral, an alignment session of
    /// the hand controller, a goto stopped by `:Q#`): Cyclops **lets go** of its target, and says
    /// it.
    Drop,
    /// A move by hand released, the guiding read back at 0: during a holding, the position read
    /// becomes the target held.
    Reframe,
    /// The tube does not move (syncs, settings, time and site…), or the gesture was refused:
    /// relayed, Cyclops keeps its target and its offset, and reads again.
    Relayed,
    /// Nothing for the target (`:hR#`, `:MF#`, a move started).
    Nothing,
}

/// The liaison's state, published as its last value at a fixed cadence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiaisonState {
    /// The liaison's software version.
    pub software: String,
    /// The transport of the line: `serial /dev/ttyAMA0 57600`, `tcp 127.0.0.1:4000`…
    pub line: String,
    pub session: Session,
    pub hypotheses: Hypotheses,
    /// The product and version read at the last opening.
    pub versions: Option<Versions>,
    /// The last valid `:GXAS#`.
    pub mount: Option<MountReading>,
    /// The site read at the last opening or check.
    pub site: Option<Site>,
    /// Refraction and encoder mode, read at the last opening, check or re-reading.
    pub settings: Option<Settings>,
    /// The last reading shows the state of a board that has just restarted (degradation F4): at
    /// home or parked, tracking stopped, target 0/0, no goto, guiding, spiral or alignment.
    pub reboot_state: bool,
    /// When a restart of the board was last detected.
    pub board_restarted_at_ns: Option<u64>,
    pub time: TimeState,
    pub exchanges: ExchangeStats,
    pub serialization: Serialization,
    /// Clients connected to the socket.
    pub clients: u32,
    /// The alignment model, as last read: by `mount.read_model`, and after a relayed frame that
    /// may change it (CT § 0, garde « réglages »). Since protocol 1.1.
    #[serde(default)]
    pub model: Option<ModelReading>,
    /// The hand controller, as the relay sees it (étude E9 § 5.2, `handset`). Since 1.1.
    #[serde(default)]
    pub handset: HandsetState,
    /// The relay: its listening point, its connections, its frames, their wait. Since 1.1.
    #[serde(default)]
    pub relay: RelayStats,
    /// The bounds of the socket's clients, and what went past them. Since 2.4.
    #[serde(default)]
    pub socket: SocketStats,
    /// The rate offset (`7_Docs/contrat-socket-liaison.md` § 4.5). Since 1.2.
    #[serde(default)]
    pub rate_offset: RateOffsetState,
    /// The mount type of the last valid `:GXAS#`, and what is verified on it (CT § 1, H3 ;
    /// `7_Docs/contrat-socket-liaison.md` § 3.1); absent until a `:GXAS#` is read. Since 1.3.
    #[serde(default)]
    pub mount_type: Option<MountType>,
    /// The commissioning, read on the board (`7_Docs/contrat-mise-en-service.md` § 3.1), without
    /// its operation, which comes with its code. Since 2.1.
    #[serde(default)]
    pub commissioning: Commissioning,
    /// **The configuration of the board's motors**, read by `:GXCS#` (CT § 3.1): what the fiche's
    /// variables are checked against (`7_Docs/contrat-enregistrement.md` § 5, S1). Absent — `null`
    /// — until a reading succeeds in the session, and again from the loss of the session; a reading
    /// that fails keeps the last one read well, with its date. Since 2.2.
    #[serde(default)]
    pub configuration: Option<Configuration>,
}

// --- the configuration of the board (protocol 2.2) -------------------------------------------

/// **The configuration of the board's motors, as it runs** (`7_Docs/contrat-socket-liaison.md`
/// § 3.1; `7_Docs/contrat-enregistrement.md` §§ 5, 10, S1): bytes 0 to 31 of `:GXCS#`, which the
/// firmware packs from the motors in RAM (`gxcsPackAxis`, `Command_GX.cpp:993-1006`). Axis 1 is
/// motor 1 (bytes 0 to 15), axis 2 motor 2 (bytes 16 to 31). Each field of an axis bears the name
/// of a variable of the fiche (`7_Docs/contrat-fiche.md` § 5.5), and its value is in the form `V`
/// of that variable, the board's units: the equality is judged on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Configuration {
    pub axis1: AxisConfiguration,
    pub axis2: AxisConfiguration,
    /// When the reading that gave it was made.
    pub read_at_ns: u64,
    /// What asked for it.
    pub cause: ReadCause,
}

/// One motor of `:GXCS#` (CT § 3.1), in the forms `V` of the fiche (§ 5.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisConfiguration {
    /// The low and high currents, mA (bytes 10-11 and 12-13 of the motor, `u16`).
    pub current: Current,
    /// The reduction × 1000 (bytes 0-3, `u32`).
    pub reduction: u32,
    /// The steps per turn of the motor (bytes 4-5, `u16`).
    pub steps_per_turn: u16,
    /// The exponent of the microsteps, 2ⁿ microsteps a step (byte 14).
    pub microsteps: u8,
    /// The direction reversed (byte 15, bit 0).
    pub reversed: bool,
    /// The driver's silent mode, as the driver was initialised with it (byte 15, bit 1): `:SXMm`
    /// writes the EEPROM alone, read again after a restart of the board (`Command_SX.cpp:703-717`).
    pub silent: bool,
    /// The backlash setting: arcseconds (bytes 6-7) and its rate in times sidereal (bytes 8-9).
    pub backlash_setting: BacklashSetting,
}

/// A motor's currents, in the board's mA.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Current {
    pub low_ma: u16,
    pub high_ma: u16,
}

/// A motor's backlash setting, in the board's arcseconds and multiple of the sidereal rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacklashSetting {
    pub arcsec: u16,
    pub rate: u16,
}

// --- the commissioning (protocol 2.1) --------------------------------------------------------

/// **The commissioning, read on the board** (`7_Docs/contrat-mise-en-service.md` § 3): its four
/// points, and `done` drawn from them. Whatever tool wrote them — the operation, the hand
/// controller through the relay, TeenAstro's application on the USB port, a firmware compiled
/// with its values fixed — `done` is only read on the board (§ 3.2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commissioning {
    /// `true`, `false` or `"unknown"` (§ 3.2): the name the conduite reads.
    pub done: Done,
    /// The hardware floor fell (§ 2.1): the commissioning cannot be done, whatever the operation.
    pub impossible: bool,
    pub points: CommissioningPoints,
    /// The last reading of the points read apart from `:GXAS#` (`:GVb#`, `:GVB#`, `:GXCS#`), and
    /// what asked for it; none since the opening of the session.
    pub read_at_ns: Option<u64>,
    pub cause: Option<ReadCause>,
}

/// `commissioning.done` (§ 3.2), in this order: `false` if a point read is `not_done` or
/// `impossible`; else `"unknown"` if a point is `unread`; else `true`. Written `true`, `false` or
/// `"unknown"` on the wire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Done {
    Yes,
    No,
    #[default]
    Unknown,
}

impl Done {
    /// Drawn from the statuses of the points (§ 3.2).
    pub fn of(statuses: &[PointStatus]) -> Done {
        if statuses
            .iter()
            .any(|s| matches!(s, PointStatus::NotDone | PointStatus::Impossible))
        {
            Done::No
        } else if statuses.contains(&PointStatus::Unread) {
            Done::Unknown
        } else {
            Done::Yes
        }
    }
}

impl Serialize for Done {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Done::Yes => s.serialize_bool(true),
            Done::No => s.serialize_bool(false),
            Done::Unknown => s.serialize_str("unknown"),
        }
    }
}

impl<'de> Deserialize<'de> for Done {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Done, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Bool(bool),
            Text(String),
        }
        match Wire::deserialize(d)? {
            Wire::Bool(true) => Ok(Done::Yes),
            Wire::Bool(false) => Ok(Done::No),
            Wire::Text(t) if t == "unknown" => Ok(Done::Unknown),
            Wire::Text(t) => Err(serde::de::Error::custom(format!(
                "done: true, false or \"unknown\", not {t:?}"
            ))),
        }
    }
}

/// What asked for a reading of the commissioning (§ 3.3). `operation` comes with the operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadCause {
    /// The opening of the session, and each reopening.
    Opening,
    /// The operation `mount.commission`, not coded yet.
    Operation,
    /// A relayed frame that may change a point.
    Relay,
    /// The periodic readings: `‹relecture mise en service›` for `:GXCS#`, the reading of the
    /// state for the tracking compensation.
    Period,
    /// `mount.read_commissioning`, or a `:GXAS#` a client asked for.
    Request,
}

/// The status of a point (§ 3.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointStatus {
    /// Read, at the value aimed at.
    Done,
    /// Read, at another value.
    NotDone,
    /// Does not apply to this board or this mount.
    NotApplicable,
    /// Not read since the opening of the session, or its reading failed.
    #[default]
    Unread,
    /// The hardware floor alone (§ 2.1).
    Impossible,
}

/// The four points (§ 1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommissioningPoints {
    pub hardware: Point<HardwareRead>,
    pub microsteps: Point<MicrostepsRead>,
    pub tracking_compensation: Point<TrackingCompensationRead>,
    pub gnss_time: Point<GnssTimeRead>,
}

impl CommissioningPoints {
    /// The four statuses, in the order of § 1.
    pub fn statuses(&self) -> [PointStatus; 4] {
        [
            self.hardware.status,
            self.microsteps.status,
            self.tracking_compensation.status,
            self.gnss_time.status,
        ]
    }
}

/// A point: its status, what was read, when, and why when it is not a value of the board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point<R> {
    pub status: PointStatus,
    /// What was read; none when nothing was.
    pub read: Option<R>,
    pub read_at_ns: Option<u64>,
    /// For `not_applicable`, `unread` and `impossible`: why (`7_Docs/contrat-mise-en-service.md`
    /// § 3.1; the words are [`why`]'s).
    pub why: Option<String>,
    /// A warning, if there is one: [`warning::TMC2160_READS_AS_2660`].
    pub warning: Option<String>,
}

impl<R> Default for Point<R> {
    /// Not read since the opening.
    fn default() -> Point<R> {
        Point {
            status: PointStatus::Unread,
            read: None,
            read_at_ns: None,
            why: Some(why::NOT_READ.into()),
            warning: None,
        }
    }
}

/// The words of a point's `why`.
pub mod why {
    /// `unread`: not read since the opening of the session.
    pub const NOT_READ: &str = "not_read";
    /// `unread`: its reading failed (an exchange failed, D4).
    pub const READ_FAILED: &str = "read_failed";
    /// `impossible`: `:GVb#` is not a TMC driver driven over SPI (1 to 4) (§ 2.1).
    pub const NOT_TMC_SPI: &str = "not_tmc_spi";
    /// `not_applicable`, the tracking compensation: an alt-az mount, type 3 or 4 (§ 2.3).
    pub const ALT_AZ: &str = "alt_az";
    /// `not_applicable`, the GNSS time: `:GVB#` is neither 240 nor 260 (§ 2.4).
    pub const BOARD: &str = "board";
    /// `not_applicable`, the GNSS time: a 240 or 260, and the patch 0006 is not in the contract
    /// (§ 2.4; § 9, É3).
    pub const PPS_PATCH_NOT_IN_CONTRACT: &str = "pps_patch_not_in_contract";
}

/// The words of a point's `warning`.
pub mod warning {
    /// `:GVB#` 240 and `:GVb#` 4: a « TMC2160 » 240 reads as a TMC2660 (§ 2.1, B-22; CT § 9,
    /// constat 31).
    pub const TMC2160_READS_AS_2660: &str = "tmc2160_reads_as_2660";
}

/// The hardware floor read: `:GVb#`, `:GVB#` (§ 2.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareRead {
    /// `:GVb#`, `AxisDriver`: −1 none, 0 STEP/DIR, 1 TMC26X, 2 TMC2130, 3 TMC5160, 4 TMC2660.
    pub driver: i32,
    /// Its name ([`driver_name`]).
    pub driver_name: String,
    /// `:GVB#`, the board: 220, 230, 240, 250 or 260.
    pub board: i32,
}

/// The name of a driver of `:GVb#` (`TeenAstroStepper.h:8-11`).
pub fn driver_name(driver: i32) -> String {
    match driver {
        -1 => "none".into(),
        0 => "step_dir".into(),
        1 => "tmc26x".into(),
        2 => "tmc2130".into(),
        3 => "tmc5160".into(),
        4 => "tmc2660".into(),
        n => format!("code_{n}"),
    }
}

/// The microsteps read: the exponents of motors 1 and 2 of `:GXCS#` (byte 14 of each), 2ⁿ
/// microsteps a step (§ 2.2) — the same reading as [`Configuration`]'s, at the same date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MicrostepsRead {
    pub axis1: u8,
    pub axis2: u8,
}

/// The tracking compensation read in a `:GXAS#` (§ 2.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackingCompensationRead {
    /// Byte 2 bits 4-5: 1 RA only, 2 both axes.
    pub value: u8,
    /// Byte 1 bits 4-6.
    pub mount_type: u8,
    /// The number of the `:GXAS#` that gave them.
    pub reading: u64,
}

/// The GNSS time (§ 2.4): the board, until `:GXTP#` enters the contract with the patch 0006.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GnssTimeRead {
    /// `:GVB#`.
    pub board: i32,
}

/// What the contract verified in alt-az only, and is not verified on another mount type (CT § 1,
/// H3, « Ce qui en dépend »): a limit of verification, not a refusal — nothing is refused for it.
pub mod unverified {
    /// The semantics of the rate offsets (CT §§ 4.9, 4.10, 6.4): the axis rates computed from the
    /// sky, `:SXRd` always accepted. Off alt-az, `:SXRd` answers `0` without two-axis
    /// compensation (degradation S72, `dec_not_compensated`).
    pub const RATE_OFFSET: &str = "rate_offset";
    /// The sequences of OPM that assume alt-az: the climb of 45° and its `:MA#` (CT § 6.5).
    pub const OPM: &str = "opm";
}

/// The mount type read, its name, and what is verified on it (CT § 1, H3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountType {
    /// Byte 1 bits 4-6 of the last valid `:GXAS#`.
    pub mount_type: u8,
    /// Its name, as [`MountStatus::mount_type_name`].
    pub name: String,
    /// Alt-az or alt-az fork (3 or 4): where the contract is verified whole.
    pub alt_az: bool,
    /// What is verified in alt-az only ([`unverified`]): empty in alt-az, `rate_offset` and `opm`
    /// on any other type.
    pub unverified: Vec<String>,
}

impl MountType {
    /// The mount type of byte 1 bits 4-6.
    pub fn of(mount_type: u8) -> MountType {
        let alt_az = matches!(mount_type, 3 | 4);
        MountType {
            mount_type,
            name: mount_type_name(mount_type),
            alt_az,
            unverified: if alt_az {
                Vec::new()
            } else {
                vec![unverified::RATE_OFFSET.into(), unverified::OPM.into()]
            },
        }
    }
}

/// The name of a mount type, byte 1 bits 4-6 (`MountTypes.h:21`).
pub fn mount_type_name(mount_type: u8) -> String {
    match mount_type {
        0 => "undefined".into(),
        1 => "german".into(),
        2 => "fork".into(),
        3 => "alt_az".into(),
        4 => "alt_az_fork".into(),
        n => format!("code_{n}"),
    }
}

/// ρ and δ: the rate offset in RA, in seconds of RA per sidereal second (the ASCOM convention,
/// CT § 4.9), and in Dec, in arcseconds per sidereal second (CT § 4.10). The arguments of
/// `mount.set_rate_offset`, two JSON numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rates {
    pub ra_rate: f64,
    pub dec_rate: f64,
}

/// Whose the rate offset read is (CT § 6.4, « Le propriétaire »).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RateOwner {
    /// Bytes 68 and 76 are, to the bit, what the liaison's last pose may have left there.
    Cyclops,
    /// They are something else, not zero.
    Other,
    /// Both are zero.
    None,
}

/// Bytes 68 and 76 of a `:GXAS#`, and the reading they come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RateReadback {
    pub reading: u64,
    pub at_ns: u64,
    /// Byte 68: ρ read, 1 − the rate in hour angle.
    pub ra_rate: f64,
    /// Byte 76: δ read.
    pub dec_rate: f64,
    /// The same, as the 16 hex digits of the `double`, byte 0 first: to the bit.
    pub ra_hex: String,
    pub dec_hex: String,
    /// Byte 0 bit 0: without it, the rate offset does nothing.
    pub tracking: bool,
    /// Byte 0 bits 2-3: 0 sidereal, 1 solar, 2 lunar, 3 target.
    pub mode: u8,
}

/// The liaison's last pose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RatePose {
    /// The request's id.
    pub id: u64,
    pub requested: Rates,
    /// What was posed: the canonical values, δ = 0 posed as the signature (CT § 4.10).
    pub posed: Rates,
    pub at_ns: u64,
}

/// The rate offset, as the liaison publishes it (`rate_offset`, `7_Docs/contrat-socket-liaison.md`
/// §§ 3.1, 4.5).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RateOffsetState {
    /// Bytes 68 and 76 of the last valid `:GXAS#`.
    pub readback: Option<RateReadback>,
    /// Their owner, after that reading.
    pub owner: Option<RateOwner>,
    /// The liaison's last pose, in this run.
    pub last_pose: Option<RatePose>,
    /// The lease left: the liaison cancels a rate offset of its own when it ends.
    pub lease_ns: Option<u64>,
    /// The mark « en vol » is present: a rate offset of Cyclops may be on the board.
    pub mark: bool,
    /// The last error writing or removing the mark's file.
    pub mark_error: Option<String>,
    /// The cancellation of the opening that failed and stays due (protocol 2.3; CT § 6.4, « À
    /// l'ouverture »), until zero is read or a pose of Cyclops replaces it; none otherwise.
    #[serde(default)]
    pub cancel_due: Option<RateCancelDue>,
}

/// Why a cancellation of the opening is due: what stood for the owner when it was decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RateCancelCause {
    /// The mark « en vol » was there.
    Mark,
    /// The first opening of a run read δ with the signature.
    Signature,
}

/// A cancellation of the opening that failed, still due (`rate_offset.cancel_due`, protocol 2.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateCancelDue {
    /// The mark or the signature, which stood for the owner.
    pub cause: RateCancelCause,
    /// When the obligation began: the first cancellation that failed.
    pub since_ns: u64,
    /// The cancellations tried for it, the first included.
    pub attempts: u64,
    /// When the last was tried.
    pub last_attempt_ns: u64,
    /// Why the last failed.
    pub last_failure: String,
    /// When the next may go: one per `‹période de reprise›` at most.
    pub next_attempt_ns: u64,
}

/// The result of `mount.set_rate_offset` and `mount.cancel_rate_offset`, on the readback of the
/// operation (`7_Docs/contrat-socket-liaison.md` § 4.5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RateOffset {
    /// ρ and δ asked for; none for a cancellation.
    pub requested: Option<Rates>,
    /// What was posed: canonical, δ = 0 posed as the signature; zero for a cancellation that sent
    /// its frames; none when nothing was sent.
    pub posed: Option<Rates>,
    /// Frames were sent: false when `mount.cancel_rate_offset` had nothing of Cyclops's to cancel.
    pub sent: bool,
    /// Bytes 68 and 76 read.
    pub ra_rate: f64,
    pub dec_rate: f64,
    /// Byte 68 is fl(1 − fl(1 − ρ)) and byte 76 δ, for the values posed, to the bit (CT §§ 4.9,
    /// 4.10); none when nothing was posed.
    #[serde(rename = "match")]
    pub matches: Option<bool>,
    /// The reply of `:SXRd`, `1` or `0` (CT § 4.10 ; degradation S72); none when it was not sent.
    pub dec_reply: Option<String>,
    /// Byte 0 bit 0.
    pub tracking: bool,
    /// Byte 0 bits 2-3.
    pub mode: u8,
    pub owner: RateOwner,
    /// The lease left.
    pub lease_ns: Option<u64>,
    /// The reading it is judged on.
    pub judged_on: crate::Readback,
}

/// The model read, and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelReading {
    #[serde(flatten)]
    pub model: Model,
    pub read_at_ns: u64,
}

/// The hand controller (étude E9 § 5.2, and the architect's two fields, 2026-10-17).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HandsetState {
    /// Connected to the relay [architect, 2026-10-17].
    pub connected: bool,
    /// Identified: on its connection, its five identification readings (`:GVP#`, `:GVN#`,
    /// `:GVD#`, `:GVB#`, `:GVb#`) relayed and answered, `TeenAstro#` first (degradation S58).
    pub identified: bool,
    /// A `:AA#` session relayed and accepted is open: the pointing's syncs are suspended (CT § 0,
    /// garde « séance `:AA#` » ; H8).
    pub aa_session: bool,
    /// A pier side asked for the next sync (`:SmE#`, `:SmW#` relayed and accepted, `E` or `W`),
    /// invisible in `:GXAS#`: the pointing's syncs are suspended until a relayed sync consumes it or
    /// `:SmN#` cancels it (proposition 9). Kept in the state for a client that (re)starts (Q2).
    pub pier_side_request: Option<String>,
    /// The last goto the hand controller launched through the relay.
    pub last_goto: Option<HandsetGoto>,
    /// The directions of a move by hand it started and has not stopped (`n`, `s`, `e`, `w`):
    /// empty, no move [architect, 2026-10-17].
    pub moving: Vec<String>,
}

/// A goto of the hand controller (`:MS#`, `:MU#`, `:MA#`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HandsetGoto {
    pub gesture: String,
    pub frame: String,
    pub reply: String,
    /// Sent to the board; false: answered `5` by the liaison, a goto being under way
    /// (proposition 3).
    pub sent: bool,
    pub accepted: bool,
    pub at_ns: u64,
    pub readback: Option<GestureReadback>,
}

/// What the reading after a gesture established (CT § 13.2, « Comment la liaison le lit »).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GestureReadback {
    /// The reading's number and date, as in `mount`.
    pub reading: u64,
    pub at_ns: u64,
    pub tracking: bool,
    /// A goto under way: byte 0 bit 1, or byte 100 bits 5-7 not 0.
    pub goto: bool,
    pub goto_state: u8,
    /// Byte 3 bits 5-7.
    pub guiding: u8,
    pub at_home: bool,
    pub park: u8,
    /// Bytes 52-67: the target.
    pub target_ra_hours: f64,
    pub target_dec_deg: f64,
    /// The position.
    pub ra_hours: f64,
    pub dec_deg: f64,
    pub alt_deg: f64,
    pub az_deg: f64,
    /// Byte 99, byte 100 bits 0-1, byte 1 bit 3.
    pub alignment_refs: u8,
    pub alignment_phase: u8,
    pub aligned: bool,
}

impl GestureReadback {
    /// From a reading.
    pub fn of(reading: u64, at_ns: u64, s: &MountStatus) -> GestureReadback {
        GestureReadback {
            reading,
            at_ns,
            tracking: s.tracking,
            goto: s.slewing || s.goto_state != 0,
            goto_state: s.goto_state,
            guiding: s.guiding.state,
            at_home: s.at_home,
            park: s.park,
            target_ra_hours: s.target_ra_hours,
            target_dec_deg: s.target_dec_deg,
            ra_hours: s.ra_hours,
            dec_deg: s.dec_deg,
            alt_deg: s.alt_deg,
            az_deg: s.az_deg,
            alignment_refs: s.alignment_refs,
            alignment_phase: s.alignment_phase,
            aligned: s.aligned,
        }
    }
}

/// The relay (CT § 0 ; `7_Docs/contrat-socket-liaison.md` § 10).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayStats {
    /// Where it listens, `127.0.0.1:4031`; none, it could not listen.
    pub listening: Option<String>,
    /// Connections accepted, and refused (a second one while the first is open).
    pub connections: u64,
    pub refused: u64,
    /// Frames sent to the board.
    pub frames: u64,
    /// Frames stopped by the guards (`:SB…#`, `:U#`, more than 27 bytes).
    pub stopped: u64,
    /// Frames answered by the liaison instead of the board (proposition 3).
    pub answered_by_liaison: u64,
    /// Frames whose reply did not come within its delay (CT § 0, « réponse perdue »).
    pub lost_replies: u64,
    /// The wait of a frame behind the work on the line, measured as an operation's: frames waiting
    /// now, served, the last wait, the longest, the total.
    pub wait: Serialization,
    /// The most frames of the hand controller in the liaison's queue at once, this run: never more
    /// than its bound (`relay_pending`). Since 2.4.
    #[serde(default)]
    pub queued_peak: u32,
    /// The most bytes of replies waiting for the hand controller at once, this run: never more than
    /// the relay's bound, beyond which it is closed (`closed_not_reading`). Since 2.4.
    #[serde(default)]
    pub outbox_peak_bytes: u32,
    /// Connections closed by the liaison because the hand controller does not read its replies.
    /// Since 2.4.
    #[serde(default)]
    pub closed_not_reading: u64,
    /// Connections on which `TCP_NODELAY` could not be set, and the last error. Since 2.4.
    #[serde(default)]
    pub nodelay_failures: u64,
    #[serde(default)]
    pub nodelay_error: Option<String>,
}

/// The bounds of the socket's clients, and what went past them
/// (`7_Docs/contrat-socket-liaison.md` §§ 2, 3.3). Since 2.4.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocketStats {
    /// The ceiling of clients connected at once (`--max-clients`).
    pub max_clients: u32,
    /// The most clients connected at once, this run.
    pub peak_clients: u32,
    /// Connections refused beyond the ceiling.
    pub refused: u64,
    /// Clients closed because they did not read even what they asked for (§ 3.3).
    pub closed_not_reading: u64,
}

/// The session on the line (CT D5 ; étude E9 § 5.2, `mount`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Session {
    /// Not identified yet since the liaison started: openings every `‹période de reprise›`.
    Searching { attempts: u64 },
    /// Open since then.
    Identified { since_ns: u64 },
    /// Lost after having been open: the mount is mute since then; openings again.
    Mute { since_ns: u64, attempts: u64 },
    /// The board answers with another product or version (H1): nothing but `#`, `:GVP#`, `:GVN#`
    /// is sent, every `‹période de reprise›`.
    UnexpectedVersion {
        product: String,
        version: String,
        attempts: u64,
    },
}

/// The hypotheses of the contract (CT § 1) the liaison checks on the wire. H2 cannot be proved
/// from the wire; H7 is the time ([`TimeState`]); H8 to H10 are not read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hypotheses {
    /// The firmware: `TeenAstro#`, and `1.6.11#` or `1.6.12#`.
    pub h1: Check,
    /// The mount type read and published (byte 1 bits 4-6, [`MountStatus::mount_type`]):
    /// `unknown` until a `:GXAS#` is read, then `holds`, **whatever the type**. Since 1.3 it is
    /// never `broken`: a type other than alt-az blocks nothing (CT § 1, H3); what is verified in
    /// alt-az only is [`LiaisonState::mount_type`].
    pub h3: Check,
    /// Motors on: byte 5 bit 3.
    pub h4: Check,
    /// The firmware's refraction off: `:GXrg#` and `:GXrt#` answer `n#`.
    pub h5: Check,
    /// No re-sync by encoders: byte 5 bit 0 at 0, or byte 5 bit 2 at 0 and `:GXEO#` at `0#`.
    pub h6: Check,
}

/// What the liaison knows of a hypothesis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "check", rename_all = "snake_case")]
pub enum Check {
    /// Not read yet.
    Unknown,
    Holds,
    /// Broken, and what was read.
    Broken {
        detail: String,
    },
}

/// `:GVP#` and `:GVN#`, as read, without their `#`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    pub product: String,
    pub version: String,
}

/// A valid `:GXAS#` (CT § 5), decoded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MountReading {
    /// Its number among the liaison's valid readings: a response judged on it names it.
    pub reading: u64,
    /// When its reply ended.
    pub read_at_ns: u64,
    /// Its age when this was published.
    pub age_ns: u64,
    pub status: MountStatus,
}

/// The packet of `:GXAS#`, field by field (CT § 5.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MountStatus {
    /// Byte 0 bit 0.
    pub tracking: bool,
    /// Byte 0 bit 1: a goto, its arrival wait included.
    pub slewing: bool,
    /// Byte 0 bits 2-3: 0 sidereal, 1 solar, 2 lunar, 3 target.
    pub tracking_mode: u8,
    /// Byte 0 bits 4-5: 0 not parked, 1 parking, 2 parked.
    pub park: u8,
    /// Byte 0 bit 6.
    pub at_home: bool,
    /// Byte 0 bit 7: beyond the pole.
    pub pier_beyond_pole: bool,
    /// Byte 1 bits 0-2: the rate of the moves by hand, 0 to 4.
    pub guide_rate: u8,
    /// Byte 1 bit 3: the model valid (in a star session, from its second star).
    pub aligned: bool,
    /// Byte 1 bits 4-6: 0 undefined, 1 German, 2 fork, 3 alt-az, 4 alt-az fork.
    pub mount_type: u8,
    /// Its name: `undefined`, `german`, `fork`, `alt_az`, `alt_az_fork`, or `code_<n>`. Since 1.3.
    #[serde(default)]
    pub mount_type_name: String,
    /// Byte 1 bit 7.
    pub spiral: bool,
    /// The guiding, decoded whole: byte 3 bits 5-7, byte 2 bits 0-3 and 7 (étude E10 § 5.2, A6).
    pub guiding: Guiding,
    /// Byte 2 bits 4-5: 1 RA only, 2 both axes.
    pub tracking_compensation: u8,
    /// Byte 2 bit 6: always 0 (CT § 5.3).
    pub motor_fault: bool,
    /// Byte 3 bits 0-4, meaningful at home or parked only (CT H7).
    pub gnss: GnssFlags,
    /// Byte 4: 0 none, 2 altitude, 4 axis 1, 5 axis 2, 6 under the pole, 7 meridian.
    pub error: u8,
    /// Byte 5 bit 0.
    pub encoders: bool,
    /// Byte 5 bit 1.
    pub encoders_calibrating: bool,
    /// Byte 5 bit 2.
    pub push_to: bool,
    /// Byte 5 bit 3.
    pub motors: bool,
    /// Byte 5 bit 4.
    pub focuser: bool,
    /// Bytes 6-11: the board's UTC, to the second, the year on two digits.
    pub utc: BoardUtc,
    /// Bytes 12-19: right ascension of the pointing, hours.
    pub ra_hours: f64,
    /// Bytes 20-27: declination of the pointing, degrees.
    pub dec_deg: f64,
    /// Bytes 28-35: altitude, degrees.
    pub alt_deg: f64,
    /// Bytes 36-43: azimuth, degrees.
    pub az_deg: f64,
    /// Bytes 44-51: local sidereal time, hours.
    pub lst_hours: f64,
    /// Bytes 52-59: right ascension of the target, hours.
    pub target_ra_hours: f64,
    /// Bytes 60-67: declination of the target, degrees.
    pub target_dec_deg: f64,
    /// Bytes 68-75: ρ, 1 − the rate in hour angle.
    pub rate_ra: f64,
    /// Bytes 76-83: δ, the offset in declination.
    pub rate_dec: f64,
    /// Bytes 84-91: the stored rates, RA and Dec.
    pub stored_rates: [i32; 2],
    /// Bytes 92-95: the focuser's position.
    pub focuser_position: u32,
    /// Bytes 96-97: the focuser's speed.
    pub focuser_speed: u16,
    /// Byte 98: the time zone × 10.
    pub utc_offset_tenths: i8,
    /// Byte 99: alignment references, 0 or 1.
    pub alignment_refs: u8,
    /// Byte 100 bits 0-1: 0 rest, 1 choice, 2 pointing, 3 re-centring.
    pub alignment_phase: u8,
    /// Byte 100 bits 2-4: the alignment star.
    pub alignment_star: u8,
    /// Byte 100 bits 5-7: 0 none, 1 equatorial, 2 alt-az, 3 flip.
    pub goto_state: u8,
}

/// The guiding state of `:GXAS#`, whole (CT § 5.3 ; étude E10 § 5.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guiding {
    /// Byte 3 bits 5-7: 0 none, 1 pulse, 2 ST4, 3 buttons, 4 axis rate.
    pub state: u8,
    /// Its name: `none`, `pulse`, `st4`, `buttons`, `axis_rate`, or `code_<n>`.
    pub state_name: String,
    /// Byte 2 bits 0-1, axis 1: 0 idle, 1 forward, 2 backward, 3 braking.
    pub axis1: u8,
    /// Byte 2 bits 2-3, axis 2, its sense depending on the pier side.
    pub axis2: u8,
    /// Byte 2 bit 7: a pulse or ST4 guiding.
    pub pulse: bool,
}

/// Byte 3 bits 0-4 of `:GXAS#` (CT H7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GnssFlags {
    /// Bit 0: a receiver found at the board's start.
    pub present: bool,
    /// Bit 1: a valid fix of less than 2 s.
    pub valid: bool,
    /// Bit 2: the board's clock within 5 s of the GNSS's.
    pub time_synced: bool,
    /// Bit 3: the site synchronised.
    pub site_synced: bool,
    /// Bit 4: the HDOP small.
    pub hdop_small: bool,
}

/// Bytes 6-11 of `:GXAS#`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardUtc {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub month: u8,
    pub day: u8,
    /// The year modulo 100.
    pub year2: u8,
}

/// The site, `:Gtf#` and `:Ggf#` (CT § 4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    /// As read, `sDD*MM:SS`.
    pub latitude: String,
    /// As read, `sDDD*MM:SS`, **west positive** (TeenAstro's convention).
    pub longitude: String,
    /// Degrees, north positive.
    pub latitude_deg: f64,
    /// Degrees, east positive (the opposite of TeenAstro's).
    pub longitude_east_deg: f64,
    pub read_at_ns: u64,
}

/// `:GXrg#`, `:GXrt#`, `:GXEO#` (CT §§ 4.3, 4.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// `forGoto`: `y#`.
    pub refraction_goto: bool,
    /// `forTracking`: `y#`.
    pub refraction_tracking: bool,
    /// 0 off, 1 to 6 beyond 60′ to 2′, 7 always.
    pub encoder_sync_mode: u8,
    pub read_at_ns: u64,
}

/// The result of `mount.check`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckResult {
    pub versions: Versions,
    pub settings: Settings,
    pub site: Site,
    pub hypotheses: Hypotheses,
}

/// The alignment model, `:GXAn#`, `:GXAr#`, `:GXAf#` (CT § 4.17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    /// `:GXAn#`.
    pub stars: u8,
    /// `:GXAr#`, as read.
    pub rms: String,
    /// `:GXAr#`, read as a number, if it is one.
    pub rms_arcsec: Option<f64>,
    /// `:GXAf#`, three characters among `C`/`-`, `P`/`-`, `I`/`-`.
    pub terms: String,
}

/// The time, as the liaison establishes it (CT H7, propositions 1 and 2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeState {
    /// The board's UTC at its last reading, seconds since the Unix epoch; absent when the
    /// reading's date is not a date.
    pub board_utc: Option<i64>,
    /// The same, written `YYYY-MM-DDTHH:MM:SSZ`.
    pub board_utc_text: Option<String>,
    /// When that reading ended.
    pub read_at_ns: Option<u64>,
    pub origin: TimeOrigin,
    /// The origin is the GNSS, or set by hand.
    pub established: bool,
    /// The established origin was kept across a restart of the liaison (proposition 2).
    pub kept_across_restart: bool,
    /// Time and date set by hand, relayed and accepted since the board's last start: the entry
    /// point of 1c (`7_Docs/contrat-socket-liaison.md`, « L'heure »).
    pub manual: ManualMarks,
    pub system_clock: SystemClockState,
}

/// Where the time comes from (CT H7, proposition 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeOrigin {
    /// The board's clock, not established: published all the same, marked so.
    NotEstablished,
    /// The board set its clock from its GNSS: read at home or parked, byte 3 bits 0, 1, 2 at 1.
    Gnss,
    /// Time and date set by hand, relayed by the liaison, accepted.
    Manual,
}

/// The marks of a setting by hand since the board's last start (proposition 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualMarks {
    pub time: bool,
    pub date: bool,
}

/// The system's clock beside the board's time. The liaison compares them (proposition 2), it does
/// not set the system's clock: chrony owns it (#310).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemClockState {
    /// The system clock minus the board's time, at the last reading, milliseconds.
    pub offset_ms: Option<i64>,
    /// The last error writing or removing the file that keeps the origin across a restart of the
    /// liaison (proposition 2, `--time-origin`); none after a write or a removal that succeeded, or
    /// a removal that found no file (the removal said since protocol 2.3).
    pub last_error: Option<String>,
}

/// The exchanges on the line (CT D1-D5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeStats {
    pub exchanges: u64,
    pub failed: u64,
    pub timeouts: u64,
    pub invalid_replies: u64,
    /// Bytes nobody asked for.
    pub unexpected_bytes: u64,
    /// `:GXAS#` of reconciliation (D4).
    pub reconciliations: u64,
    pub consecutive_failures: u32,
    pub openings: u64,
    pub session_losses: u64,
}

/// The wait of a request behind the work already on the line (étude E10 § 6.3, A7).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Serialization {
    /// Requests waiting now.
    pub queued: u32,
    /// Requests served.
    pub served: u64,
    pub last_wait_ns: Option<u64>,
    pub max_wait_ns: u64,
    pub total_wait_ns: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_written_with_its_state_by_name() {
        let s = Session::Mute {
            since_ns: 5,
            attempts: 2,
        };
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"state":"mute","since_ns":5,"attempts":2}"#
        );
        assert_eq!(
            serde_json::to_string(&Check::Broken {
                detail: "y#".into()
            })
            .unwrap(),
            r#"{"check":"broken","detail":"y#"}"#
        );
    }

    /// The mount type: its name, and what is verified in alt-az only — empty in alt-az, the rate
    /// offset and OPM on any other type, the undefined and an unknown code included.
    #[test]
    fn a_mount_type_says_its_name_and_what_is_verified_on_it() {
        for (code, name) in [(3, "alt_az"), (4, "alt_az_fork")] {
            let t = MountType::of(code);
            assert_eq!((t.name.as_str(), t.alt_az), (name, true));
            assert!(t.unverified.is_empty(), "{t:?}");
        }
        for (code, name) in [(0, "undefined"), (1, "german"), (2, "fork"), (7, "code_7")] {
            let t = MountType::of(code);
            assert_eq!((t.name.as_str(), t.alt_az), (name, false));
            assert_eq!(t.unverified, [unverified::RATE_OFFSET, unverified::OPM]);
        }
        assert_eq!(
            serde_json::to_value(MountType::of(1)).unwrap(),
            serde_json::json!({
                "mount_type": 1, "name": "german", "alt_az": false,
                "unverified": ["rate_offset", "opm"],
            })
        );
    }

    /// `done` is `true`, `false` or `"unknown"` on the wire, drawn from the points in the order of
    /// `7_Docs/contrat-mise-en-service.md` § 3.2; a state without `commissioning` (before 2.1)
    /// reads every point unread.
    #[test]
    fn done_is_drawn_from_the_points_and_written_true_false_or_unknown() {
        use PointStatus as P;
        let of = |statuses: [P; 4]| Done::of(&statuses);
        assert_eq!(
            of([P::Done, P::NotApplicable, P::Done, P::NotApplicable]),
            Done::Yes
        );
        assert_eq!(
            of([P::Done, P::Unread, P::Done, P::NotApplicable]),
            Done::Unknown
        );
        // What is read is enough to say false, an unread point beside it.
        assert_eq!(of([P::Unread, P::NotDone, P::Unread, P::Unread]), Done::No);
        assert_eq!(of([P::Impossible, P::Done, P::Unread, P::Unread]), Done::No);
        for (done, text) in [
            (Done::Yes, "true"),
            (Done::No, "false"),
            (Done::Unknown, r#""unknown""#),
        ] {
            assert_eq!(serde_json::to_string(&done).unwrap(), text);
            assert_eq!(serde_json::from_str::<Done>(text).unwrap(), done);
        }
        assert!(serde_json::from_str::<Done>(r#""yes""#).is_err());
        let c = Commissioning::default();
        assert_eq!(c.done, Done::Unknown);
        assert_eq!(c.points.statuses(), [P::Unread; 4]);
        assert_eq!(c.points.hardware.why.as_deref(), Some(why::NOT_READ));
        assert_eq!(
            serde_json::to_value(&c.points.microsteps).unwrap(),
            serde_json::json!({
                "status": "unread", "read": null, "read_at_ns": null, "why": "not_read",
                "warning": null,
            })
        );
        assert_eq!(driver_name(3), "tmc5160");
        assert_eq!(driver_name(-1), "none");
        assert_eq!(driver_name(7), "code_7");
    }

    /// The configuration on the wire: each axis's fields are the fiche's variables, each value in
    /// its form `V` (`7_Docs/contrat-fiche.md` § 5.5); absent, it is `null`, and a state of 2.1,
    /// without the field, reads it absent — never a zero.
    #[test]
    fn the_configuration_is_written_in_the_forms_of_the_fiche_and_null_until_read() {
        let axis = AxisConfiguration {
            current: Current {
                low_ma: 600,
                high_ma: 1200,
            },
            reduction: 720_000,
            steps_per_turn: 200,
            microsteps: 8,
            reversed: true,
            silent: false,
            backlash_setting: BacklashSetting {
                arcsec: 300,
                rate: 32,
            },
        };
        let c = Configuration {
            axis1: axis.clone(),
            axis2: axis,
            read_at_ns: 7,
            cause: ReadCause::Opening,
        };
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(
            v["axis1"],
            serde_json::json!({
                "current": {"low_ma": 600, "high_ma": 1200},
                "reduction": 720000,
                "steps_per_turn": 200,
                "microsteps": 8,
                "reversed": true,
                "silent": false,
                "backlash_setting": {"arcsec": 300, "rate": 32},
            })
        );
        assert_eq!(
            (&v["read_at_ns"], &v["cause"]),
            (&7.into(), &"opening".into())
        );
        assert_eq!(serde_json::from_value::<Configuration>(v).unwrap(), c);
        #[derive(Deserialize)]
        struct Older {
            #[serde(default)]
            configuration: Option<Configuration>,
        }
        let older: Older = serde_json::from_str("{}").unwrap();
        assert_eq!(older.configuration, None);
        let none: Option<Configuration> = None;
        assert_eq!(serde_json::to_string(&none).unwrap(), "null");
    }

    /// A `:GXAS#` at rest: no goto, no guiding, all zero.
    fn status_at_rest() -> MountStatus {
        MountStatus {
            tracking: true,
            slewing: false,
            tracking_mode: 0,
            park: 0,
            at_home: false,
            pier_beyond_pole: false,
            guide_rate: 0,
            aligned: false,
            mount_type: 3,
            mount_type_name: "alt_az".into(),
            spiral: false,
            guiding: Guiding {
                state: 0,
                state_name: "none".into(),
                axis1: 0,
                axis2: 0,
                pulse: false,
            },
            tracking_compensation: 0,
            motor_fault: false,
            gnss: GnssFlags {
                present: false,
                valid: false,
                time_synced: false,
                site_synced: false,
                hdop_small: false,
            },
            error: 0,
            encoders: false,
            encoders_calibrating: false,
            push_to: false,
            motors: true,
            focuser: false,
            utc: BoardUtc {
                hour: 0,
                minute: 0,
                second: 0,
                month: 1,
                day: 1,
                year2: 26,
            },
            ra_hours: 0.0,
            dec_deg: 0.0,
            alt_deg: 0.0,
            az_deg: 0.0,
            lst_hours: 0.0,
            target_ra_hours: 0.0,
            target_dec_deg: 0.0,
            rate_ra: 0.0,
            rate_dec: 0.0,
            stored_rates: [0, 0],
            focuser_position: 0,
            focuser_speed: 0,
            utc_offset_tenths: 0,
            alignment_refs: 0,
            alignment_phase: 0,
            alignment_star: 0,
            goto_state: 0,
        }
    }

    #[test]
    fn a_gesture_readback_says_a_goto_from_either_byte_and_no_goto_from_neither() {
        // CT § 13.2: a goto under way is byte 0 bit 1, or byte 100 bits 5-7 not 0.
        let rest = status_at_rest();
        assert!(
            !GestureReadback::of(1, 1, &rest).goto,
            "neither byte says a goto"
        );
        let arrival = MountStatus {
            goto_state: 2,
            ..status_at_rest()
        };
        assert!(
            GestureReadback::of(2, 2, &arrival).goto,
            "goto_state alone: the arrival wait, not slewing"
        );
        let slewing = MountStatus {
            slewing: true,
            ..status_at_rest()
        };
        assert!(GestureReadback::of(3, 3, &slewing).goto, "slewing alone");
    }
}
