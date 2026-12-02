// SOURCE: cyclops — 4_Firmware/messages/src/reason.rs, the single table of refusal reasons
// AUTHOR: engineer
// DATE: 2026-10-17 (the reasons of the holding: 2026-10-18, #163; the texts pinned: 2026-10-18,
// #183; `hypothesis_broken` no longer names the mount type: 2026-10-21, #201)
// STATUS: active

//! **The single table of reasons.** Every refusal, by every process of Cyclops, takes its reason
//! from this table: one identifier per reason, the short text of the HAT (two lines, `/` between
//! them) and the phrase of the panel and of the journal. It began as the table of étude E9 § 5.4,
//! which now points here instead of keeping a table of its own [architect, 2026-10-24]. **A new
//! reason is added here, never beside it**: it is proposed in the contract that uses it, and added
//! by the ticket that codes it (`7_Docs/contrat-socket-liaison.md` § 5). The sections below say
//! where each reason comes from.
//!
//! On the wire a reason is its identifier, a `snake_case` string. A peer that reads a reason its
//! version does not know reads [`Reason::Unknown`], and still has the refusal.

use serde::{Deserialize, Serialize};

/// A reason for a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    // --- Étude E9 § 5.4, as written ---------------------------------------------------------
    /// The mount is not identified yet.
    MountSearching,
    /// The mount does not answer any more.
    MountMute,
    /// The board carries a version Cyclops does not know (contract H1).
    MountUnexpectedVersion,
    /// Neither time nor site established.
    NoTimeSite,
    /// A goto, a guiding or a park is under way.
    MountBusy,
    /// An alignment session is already open.
    SessionOpen,
    /// The hand controller aligns (`:AA#` session).
    HandsetSession,
    /// No frame from the camera.
    CameraAbsent,
    /// No recent valid solution.
    NoSolve,
    /// The target is under the mount's minimum altitude.
    BelowHorizon,
    /// A hypothesis of the contract does not hold (refraction, motors, encoders…). Not the mount
    /// type since #201 (CT § 1, H3): its phrase no longer names it.
    HypothesisBroken,
    /// An init or a sync is under way.
    ProcedureRunning,
    /// Motors off: no movement.
    PushTo,
    /// The site is changed only at home or parked.
    NeedsHomeOrPark,
    /// The setting erases the model, restarts the board or breaks a hypothesis: confirm.
    ConfirmationNeeded,
    // --- Étude E9 § 5.3, used by its actions, not in its § 5.4 -------------------------------
    /// The action does not belong to the procedure's current step.
    WrongStep,
    /// A value outside its bounds.
    OutOfRange,
    /// The hand controller is not ready to take the screen.
    HandsetNotReady,
    // --- Étude E10 § 5.3 and § 8.1 A9 --------------------------------------------------------
    /// An external guider guides the mount: the pointing suspends its holding.
    ExternalGuiding,
    // --- Added by the liaison (#142) ---------------------------------------------------------
    /// The publisher does not know this action (E10 § 6.3, A5).
    UnknownAction,
    /// The peer speaks another major version of the protocol.
    IncompatibleVersion,
    /// The request is malformed, has bad arguments, or comes before the `hello`.
    BadRequest,
    /// An exchange of the operation with the mount failed (delay expired, invalid reply,
    /// unexpected bytes): the liaison reconciles, by reading the state again (contract D4).
    ExchangeFailed,
    /// Too many requests already wait for the liaison.
    QueueFull,
    // --- Added for the holding (K4, #163; `7_Docs/contrat-socket-liaison.md` § 5) --------------
    // Reasons of the phase `suspended` the pointing publishes (degradation § 3.1, § 5.11): the
    // table is kept before their first use, the pointing's (K7).
    /// The holding suspended while the tracking is read stopped (degradation S73).
    TrackingStopped,
    /// The hand controller or another client cleared or replaced Cyclops's rate offset: the
    /// holding waits for an action of the user (degradation S71, S75, S76).
    TrackingRateChanged,
    /// The holding diverges despite the calibration and the large gap, or a command out of bounds
    /// was asked for (degradation S78, S100).
    HoldingImpossible,
    /// `:SXRd` answered `0`: the board compensates the RA alone (degradation S72).
    DecNotCompensated,
    // --- Added for the bounds of the liaison's clients (#394; `7_Docs/contrat-socket-liaison.md`
    // §§ 2, 3.3, 5) -----------------------------------------------------------------------------
    /// A client went past a bound of the publisher — a connection beyond its ceiling of clients,
    /// or a client that does not read even what it asked for: the publisher closes it.
    OverLimit,
    /// A reason this version does not know: a newer peer sent it.
    #[serde(other)]
    Unknown,
}

impl Reason {
    /// Every reason of the table, in its order.
    pub const ALL: [Reason; 30] = [
        Reason::MountSearching,
        Reason::MountMute,
        Reason::MountUnexpectedVersion,
        Reason::NoTimeSite,
        Reason::MountBusy,
        Reason::SessionOpen,
        Reason::HandsetSession,
        Reason::CameraAbsent,
        Reason::NoSolve,
        Reason::BelowHorizon,
        Reason::HypothesisBroken,
        Reason::ProcedureRunning,
        Reason::PushTo,
        Reason::NeedsHomeOrPark,
        Reason::ConfirmationNeeded,
        Reason::WrongStep,
        Reason::OutOfRange,
        Reason::HandsetNotReady,
        Reason::ExternalGuiding,
        Reason::UnknownAction,
        Reason::IncompatibleVersion,
        Reason::BadRequest,
        Reason::ExchangeFailed,
        Reason::QueueFull,
        Reason::TrackingStopped,
        Reason::TrackingRateChanged,
        Reason::HoldingImpossible,
        Reason::DecNotCompensated,
        Reason::OverLimit,
        Reason::Unknown,
    ];

    /// The identifier, as on the wire.
    pub fn id(self) -> &'static str {
        match self {
            Reason::MountSearching => "mount_searching",
            Reason::MountMute => "mount_mute",
            Reason::MountUnexpectedVersion => "mount_unexpected_version",
            Reason::NoTimeSite => "no_time_site",
            Reason::MountBusy => "mount_busy",
            Reason::SessionOpen => "session_open",
            Reason::HandsetSession => "handset_session",
            Reason::CameraAbsent => "camera_absent",
            Reason::NoSolve => "no_solve",
            Reason::BelowHorizon => "below_horizon",
            Reason::HypothesisBroken => "hypothesis_broken",
            Reason::ProcedureRunning => "procedure_running",
            Reason::PushTo => "push_to",
            Reason::NeedsHomeOrPark => "needs_home_or_park",
            Reason::ConfirmationNeeded => "confirmation_needed",
            Reason::WrongStep => "wrong_step",
            Reason::OutOfRange => "out_of_range",
            Reason::HandsetNotReady => "handset_not_ready",
            Reason::ExternalGuiding => "external_guiding",
            Reason::UnknownAction => "unknown_action",
            Reason::IncompatibleVersion => "incompatible_version",
            Reason::BadRequest => "bad_request",
            Reason::ExchangeFailed => "exchange_failed",
            Reason::QueueFull => "queue_full",
            Reason::TrackingStopped => "tracking_stopped",
            Reason::TrackingRateChanged => "tracking_rate_changed",
            Reason::HoldingImpossible => "holding_impossible",
            Reason::DecNotCompensated => "dec_not_compensated",
            Reason::OverLimit => "over_limit",
            Reason::Unknown => "unknown",
        }
    }

    /// The text of the HAT: two lines, separated by ` / ` (E9 § 5.4, « HAT »). E9 gives none for
    /// `needs_home_or_park` and `confirmation_needed`, shown on the panel only.
    pub fn hat(self) -> &'static str {
        match self {
            Reason::MountSearching => "Monture / recherche",
            Reason::MountMute => "Monture / muette",
            Reason::MountUnexpectedVersion => "Monture / version x.y",
            Reason::NoTimeSite => "Ni heure / ni lieu",
            Reason::MountBusy => "Monture / occupée",
            Reason::SessionOpen => "Séance / ouverte",
            Reason::HandsetSession => "Raquette / alignement",
            Reason::CameraAbsent => "Caméra / absente",
            Reason::NoSolve => "Ciel / perdu",
            Reason::BelowHorizon => "Sous / l'horizon",
            Reason::HypothesisBroken => "Réglage / incompatible",
            Reason::ProcedureRunning => "Procédure / en cours",
            Reason::PushTo => "Push-to",
            Reason::NeedsHomeOrPark => "—",
            Reason::ConfirmationNeeded => "—",
            Reason::WrongStep => "Étape / incorrecte",
            Reason::OutOfRange => "Valeur / hors bornes",
            Reason::HandsetNotReady => "Raquette / pas prête",
            Reason::ExternalGuiding => "Guidage / externe",
            Reason::UnknownAction => "Action / inconnue",
            Reason::IncompatibleVersion => "Version / incompatible",
            Reason::BadRequest => "Requête / invalide",
            Reason::ExchangeFailed => "Monture / échange raté",
            Reason::QueueFull => "Liaison / occupée",
            Reason::TrackingStopped => "Suivi / arrêté",
            Reason::TrackingRateChanged => "Vitesse de / suivi changée",
            Reason::HoldingImpossible => "Tenue / impossible",
            Reason::DecNotCompensated => "Dec non / compensée",
            Reason::OverLimit => "Client / hors bornes",
            Reason::Unknown => "Motif / inconnu",
        }
    }

    /// The phrase of the panel and of the journal (E9 § 5.4, « Panneau »).
    pub fn panel(self) -> &'static str {
        match self {
            Reason::MountSearching => "La monture n'est pas encore identifiée.",
            Reason::MountMute => "La monture ne répond plus depuis … s.",
            Reason::MountUnexpectedVersion => {
                "La carte porte une version que Cyclops ne connaît pas (spec H1) : il n'agit pas."
            }
            Reason::NoTimeSite => {
                "Le GNSS n'a pas encore donné l'heure et le lieu. Attendez, ou réglez-les (raquette, onglet TeenAstro)."
            }
            Reason::MountBusy => "Un goto, un guidage ou un parc est en cours.",
            Reason::SessionOpen => "Une séance d'alignement est déjà ouverte.",
            Reason::HandsetSession => {
                "La raquette aligne (séance `:AA#`) : Cyclops attend qu'elle ait fini."
            }
            Reason::CameraAbsent => {
                "Aucune trame de la caméra : Cyclops n'agit pas sur la monture."
            }
            Reason::NoSolve => "Pas de résolution valide récente.",
            Reason::BelowHorizon => "La cible est sous la hauteur minimale de la monture.",
            Reason::HypothesisBroken => {
                "La réfraction du firmware est active, les moteurs sont coupés ou les codeurs recalent la monture : OPM ne peut pas tourner."
            }
            Reason::ProcedureRunning => "Une init ou une sync est en cours.",
            Reason::PushTo => "Moteurs coupés (fin de projet) : pas de mouvement.",
            Reason::NeedsHomeOrPark => "Le lieu ne se modifie qu'à la maison ou au parc.",
            Reason::ConfirmationNeeded => {
                "Ce réglage efface le modèle / redémarre la carte / rompt une hypothèse : confirmez."
            }
            Reason::WrongStep => "Cette action n'est pas celle de l'étape en cours.",
            Reason::OutOfRange => "La valeur est hors de ses bornes.",
            Reason::HandsetNotReady => "La raquette n'est pas prête à prendre l'écran.",
            Reason::ExternalGuiding => {
                "Un guideur externe guide la monture : Cyclops suspend sa tenue."
            }
            Reason::UnknownAction => {
                "Ce processus ne connaît pas cette action : il est d'une version plus ancienne que le client."
            }
            Reason::IncompatibleVersion => {
                "Le client et le processus ne parlent pas la même version majeure du protocole."
            }
            Reason::BadRequest => "La demande est mal formée, ou arrive avant le hello.",
            Reason::ExchangeFailed => {
                "Un échange avec la monture a échoué (délai expiré, réponse invalide) : la liaison relit l'état."
            }
            Reason::QueueFull => "Trop de demandes attendent déjà la liaison.",
            Reason::TrackingStopped => {
                "Le suivi est arrêté : la tenue est suspendue jusqu'à ce qu'il reprenne."
            }
            Reason::TrackingRateChanged => {
                "La vitesse de suivi a été changée (raquette ou autre client) : la tenue attend votre action."
            }
            Reason::HoldingImpossible => {
                "La tenue diverge malgré la calibration et le grand écart, ou une commande hors bornes a été demandée."
            }
            Reason::DecNotCompensated => {
                "La carte ne compense que l'AD (`:SXRd` répond 0) : pas de tenue sur l'AD seule."
            }
            Reason::OverLimit => {
                "Le client a passé une borne du processus (trop de clients connectés, ou il ne lit pas ce qu'il a demandé) : le processus le ferme."
            }
            Reason::Unknown => "Un motif que cette version ne connaît pas.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_is_written_as_its_identifier() {
        for reason in Reason::ALL {
            let json = serde_json::to_string(&reason).unwrap();
            assert_eq!(json, format!("\"{}\"", reason.id()));
            assert_eq!(serde_json::from_str::<Reason>(&json).unwrap(), reason);
            assert!(!reason.hat().is_empty() && !reason.panel().is_empty());
        }
    }

    #[test]
    fn the_identifiers_are_unique() {
        let mut ids: Vec<&str> = Reason::ALL.iter().map(|r| r.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Reason::ALL.len());
    }

    #[test]
    fn a_reason_from_a_newer_peer_reads_as_unknown() {
        assert_eq!(
            serde_json::from_str::<Reason>("\"camera_on_fire\"").unwrap(),
            Reason::Unknown
        );
    }

    #[test]
    fn the_reasons_of_e9_are_there_as_e9_names_them() {
        // E9 § 5.4, in its order: the liaison's refusals take the same names (degradation § 3.1).
        let e9 = [
            "mount_searching",
            "mount_mute",
            "mount_unexpected_version",
            "no_time_site",
            "mount_busy",
            "session_open",
            "handset_session",
            "camera_absent",
            "no_solve",
            "below_horizon",
            "hypothesis_broken",
            "procedure_running",
            "push_to",
            "needs_home_or_park",
            "confirmation_needed",
        ];
        for (reason, id) in Reason::ALL.iter().zip(e9) {
            assert_eq!(reason.id(), id);
        }
    }

    #[test]
    fn every_text_of_the_hat_and_of_the_panel_is_pinned_to_the_table() {
        // `reason.rs` is the reference table of the HAT's texts and of the panel's phrases
        // (`7_Docs/contrat-socket-liaison.md` § 5): the 15 reasons of E9 § 5.4 are pinned to E9's
        // texts, which the code reproduces as they are; the 15 others, `unknown` included, to
        // their value in this file, copied literally — a text changes on purpose, this test with
        // it; the column « Ce qu'il dit » of the socket contract § 5 is a gloss, not a text to
        // show [arbitrage de l'architecte, 2026-10-18].
        let e9 = [
            (
                Reason::MountSearching,
                "Monture / recherche",
                "La monture n'est pas encore identifiée.",
            ),
            (
                Reason::MountMute,
                "Monture / muette",
                "La monture ne répond plus depuis … s.",
            ),
            (
                Reason::MountUnexpectedVersion,
                "Monture / version x.y",
                "La carte porte une version que Cyclops ne connaît pas (spec H1) : il n'agit pas.",
            ),
            (
                Reason::NoTimeSite,
                "Ni heure / ni lieu",
                "Le GNSS n'a pas encore donné l'heure et le lieu. Attendez, ou réglez-les (raquette, onglet TeenAstro).",
            ),
            (
                Reason::MountBusy,
                "Monture / occupée",
                "Un goto, un guidage ou un parc est en cours.",
            ),
            (
                Reason::SessionOpen,
                "Séance / ouverte",
                "Une séance d'alignement est déjà ouverte.",
            ),
            (
                Reason::HandsetSession,
                "Raquette / alignement",
                "La raquette aligne (séance `:AA#`) : Cyclops attend qu'elle ait fini.",
            ),
            (
                Reason::CameraAbsent,
                "Caméra / absente",
                "Aucune trame de la caméra : Cyclops n'agit pas sur la monture.",
            ),
            (
                Reason::NoSolve,
                "Ciel / perdu",
                "Pas de résolution valide récente.",
            ),
            (
                Reason::BelowHorizon,
                "Sous / l'horizon",
                "La cible est sous la hauteur minimale de la monture.",
            ),
            (
                Reason::HypothesisBroken,
                "Réglage / incompatible",
                "La réfraction du firmware est active, les moteurs sont coupés ou les codeurs recalent la monture : OPM ne peut pas tourner.",
            ),
            (
                Reason::ProcedureRunning,
                "Procédure / en cours",
                "Une init ou une sync est en cours.",
            ),
            (
                Reason::PushTo,
                "Push-to",
                "Moteurs coupés (fin de projet) : pas de mouvement.",
            ),
            (
                Reason::NeedsHomeOrPark,
                "—",
                "Le lieu ne se modifie qu'à la maison ou au parc.",
            ),
            (
                Reason::ConfirmationNeeded,
                "—",
                "Ce réglage efface le modèle / redémarre la carte / rompt une hypothèse : confirmez.",
            ),
        ];
        let others = [
            (
                Reason::WrongStep,
                "Étape / incorrecte",
                "Cette action n'est pas celle de l'étape en cours.",
            ),
            (
                Reason::OutOfRange,
                "Valeur / hors bornes",
                "La valeur est hors de ses bornes.",
            ),
            (
                Reason::HandsetNotReady,
                "Raquette / pas prête",
                "La raquette n'est pas prête à prendre l'écran.",
            ),
            (
                Reason::ExternalGuiding,
                "Guidage / externe",
                "Un guideur externe guide la monture : Cyclops suspend sa tenue.",
            ),
            (
                Reason::UnknownAction,
                "Action / inconnue",
                "Ce processus ne connaît pas cette action : il est d'une version plus ancienne que le client.",
            ),
            (
                Reason::IncompatibleVersion,
                "Version / incompatible",
                "Le client et le processus ne parlent pas la même version majeure du protocole.",
            ),
            (
                Reason::BadRequest,
                "Requête / invalide",
                "La demande est mal formée, ou arrive avant le hello.",
            ),
            (
                Reason::ExchangeFailed,
                "Monture / échange raté",
                "Un échange avec la monture a échoué (délai expiré, réponse invalide) : la liaison relit l'état.",
            ),
            (
                Reason::QueueFull,
                "Liaison / occupée",
                "Trop de demandes attendent déjà la liaison.",
            ),
            (
                Reason::TrackingStopped,
                "Suivi / arrêté",
                "Le suivi est arrêté : la tenue est suspendue jusqu'à ce qu'il reprenne.",
            ),
            (
                Reason::TrackingRateChanged,
                "Vitesse de / suivi changée",
                "La vitesse de suivi a été changée (raquette ou autre client) : la tenue attend votre action.",
            ),
            (
                Reason::HoldingImpossible,
                "Tenue / impossible",
                "La tenue diverge malgré la calibration et le grand écart, ou une commande hors bornes a été demandée.",
            ),
            (
                Reason::DecNotCompensated,
                "Dec non / compensée",
                "La carte ne compense que l'AD (`:SXRd` répond 0) : pas de tenue sur l'AD seule.",
            ),
            (
                Reason::OverLimit,
                "Client / hors bornes",
                "Le client a passé une borne du processus (trop de clients connectés, ou il ne lit pas ce qu'il a demandé) : le processus le ferme.",
            ),
            (
                Reason::Unknown,
                "Motif / inconnu",
                "Un motif que cette version ne connaît pas.",
            ),
        ];
        assert_eq!(e9.len() + others.len(), Reason::ALL.len());
        for (pinned, reason) in e9.iter().chain(others.iter()).zip(Reason::ALL) {
            assert_eq!(pinned.0, reason);
            assert_eq!(reason.hat(), pinned.1, "{}", reason.id());
            assert_eq!(reason.panel(), pinned.2, "{}", reason.id());
        }
    }

    #[test]
    fn the_reasons_of_the_holding_are_those_of_the_socket_contract() {
        // `7_Docs/contrat-socket-liaison.md` § 5, the four reasons K4 adds to the single table.
        for id in [
            "tracking_stopped",
            "tracking_rate_changed",
            "holding_impossible",
            "dec_not_compensated",
        ] {
            let reason: Reason = serde_json::from_str(&format!("\"{id}\"")).unwrap();
            assert_ne!(reason, Reason::Unknown, "{id}");
            assert!(Reason::ALL.contains(&reason));
        }
    }
}
