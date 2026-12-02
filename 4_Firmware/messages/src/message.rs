// SOURCE: cyclops — 4_Firmware/messages/src/message.rs, the messages of the protocol
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The messages. Each is one JSON object on one line ([`crate::framing`]), tagged by its `type`.
//!
//! **Between a publisher and a client.**
//! 1. On connection, the publisher sends its [`Hello`]: its protocol version, its name, its
//!    software version, its instance (when it started), and the actions it accepts.
//! 2. The client answers with its own [`Hello`]. A client of another major version gets a
//!    [`Goodbye`] (`incompatible_version`) and the connection closes.
//! 3. The client may [`Subscribe`] to the publisher's states and events, with « since n » for the
//!    events, and may send [`Request`]s.
//! 4. The publisher sends its [`State`] at a fixed cadence, even without change (its sign of life
//!    for its subscribers), each [`Event`] as it happens, numbered, and **one [`Response`] for
//!    every request**: accepted with its result, or refused with a [`Reason`].
//!
//! **Towards the supervisor**, the publisher sends a [`Heartbeat`] from its main loop
//! ([`crate::heartbeat`]).
//!
//! **What stays open.** A field a peer does not know is ignored. A message whose `type` a client
//! does not know is skipped ([`Message::parse`] says so apart from a malformed line). An action is
//! a name in a table: adding one changes neither the format nor the existing clients, and an action
//! a publisher does not know is refused with `unknown_action`. An action whose outcome is judged
//! on a later reading of the state, not on a reply (the user's lane of the liaison, and one day the
//! pulse guide), says so in its [`ActionInfo`], and its [`Response`] names the reading that judged
//! it ([`Readback`]).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::reason::Reason;
use crate::version::Version;

/// Every message of the protocol.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Hello(Hello),
    Subscribe(Subscribe),
    Request(Request),
    Response(Response),
    State(State),
    Event(Event),
    Gap(Gap),
    Goodbye(Goodbye),
    Heartbeat(Heartbeat),
}

/// Why a line is not a message this version knows.
#[derive(Debug, PartialEq)]
pub enum ParseError {
    /// Not a JSON object, or a known `type` with the wrong fields.
    Malformed(String),
    /// A JSON object whose `type` this version does not know: a newer peer's message, to skip.
    UnknownType(String),
}

impl Message {
    /// Reads one line (without its `\n`).
    pub fn parse(line: &[u8]) -> Result<Message, ParseError> {
        let value: Value =
            serde_json::from_slice(line).map_err(|e| ParseError::Malformed(e.to_string()))?;
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| ParseError::Malformed("no \"type\"".to_string()))?
            .to_string();
        const KNOWN: [&str; 9] = [
            "hello",
            "subscribe",
            "request",
            "response",
            "state",
            "event",
            "gap",
            "goodbye",
            "heartbeat",
        ];
        if !KNOWN.contains(&kind.as_str()) {
            return Err(ParseError::UnknownType(kind));
        }
        serde_json::from_value(value).map_err(|e| ParseError::Malformed(e.to_string()))
    }

    /// The message as one line, `\n` included.
    pub fn to_line(&self) -> Vec<u8> {
        let mut line = serde_json::to_vec(self).expect("a message always encodes");
        line.push(b'\n');
        line
    }
}

/// The first message of each peer (étude E9 § 5.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    /// The protocol version the peer speaks.
    pub protocol: Version,
    /// Who the peer is: `liaison`, `pointing`, `hat`…
    pub peer: String,
    /// The peer's software version.
    pub software: String,
    /// For a publisher: when this run of it started, on `CLOCK_BOOTTIME`, in nanoseconds. Its
    /// event numbers belong to this run: a client that finds another instance than the one it knew
    /// does not ask « since n » (a process that restarts does not replay its history: Q2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<u64>,
    /// For a publisher: the actions it accepts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ActionInfo>,
}

/// An action a publisher accepts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionInfo {
    /// Its name.
    pub name: String,
    /// On what its outcome is judged.
    pub judged: Judged,
}

/// On what the outcome of an action is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Judged {
    /// On the replies of the frames it sent.
    Reply,
    /// On a reading of the state made after its frames: the frames answer nothing, or their reply
    /// does not say what they did (contract § 13.1, « Après » ; étude E10 § 6.3, point 2). The
    /// response names that reading ([`Readback`]).
    Readback,
}

/// A client's subscription. A second one replaces the first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscribe {
    /// The states, at the publisher's cadence.
    #[serde(default)]
    pub states: bool,
    /// The events, from now on, or from `since`.
    #[serde(default)]
    pub events: bool,
    /// The last event number the client has: the publisher sends again the events after it that
    /// it still keeps, preceded by a [`Gap`] if some are no longer kept. Only for the instance the
    /// client knew ([`Hello::instance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
}

/// A request for an action (an operation of the liaison, an action of the interface…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// Chosen by the client; given back in the response.
    pub id: u64,
    /// The action's name.
    pub action: String,
    /// Its arguments, as the action defines them; `null` when it takes none.
    #[serde(default)]
    pub args: Value,
}

/// The answer to a request: there is always one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Response {
    /// The request's id; absent when the line could not be read as a request.
    pub id: Option<u64>,
    pub outcome: Outcome,
    /// How long the request waited behind the work already under way on the resource (for the
    /// liaison: behind the operation or the reading on the line; étude E10 § 6.3, point 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waited_ns: Option<u64>,
    /// How long the action itself took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ran_ns: Option<u64>,
    /// The reading that judged it, for an action judged on a readback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged_on: Option<Readback>,
}

/// The outcome of an action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Accepted {
        #[serde(default)]
        result: Value,
    },
    Refused {
        reason: Reason,
        #[serde(default)]
        detail: String,
    },
}

/// A reading of the state, as a response refers to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Readback {
    /// Its number among the publisher's readings.
    pub reading: u64,
    /// When it ended, on `CLOCK_BOOTTIME`, in nanoseconds.
    pub at_ns: u64,
}

/// A state, published as its last value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub publisher: String,
    /// Grows by one at each publication of this run.
    pub seq: u64,
    /// When it was published, on `CLOCK_BOOTTIME`, in nanoseconds.
    pub at_ns: u64,
    /// The publisher's state; its shape is the publisher's ([`crate::liaison::LiaisonState`]).
    pub body: Value,
}

/// An event, numbered by its publisher.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub publisher: String,
    /// From 1, by one, for each event of this run of the publisher.
    pub seq: u64,
    /// When it happened, on `CLOCK_BOOTTIME`, in nanoseconds.
    pub at_ns: u64,
    /// What happened; the publisher's vocabulary ([`crate::liaison::event`]).
    pub kind: String,
    #[serde(default)]
    pub body: Value,
}

/// Events a subscriber asked for that the publisher no longer keeps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gap {
    pub publisher: String,
    /// What the subscriber asked: the events after this one.
    pub since: u64,
    /// The first event the publisher still keeps (or the next one, if it keeps none).
    pub first_kept: u64,
}

/// The publisher closes the connection, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goodbye {
    pub reason: Reason,
    #[serde(default)]
    pub detail: String,
}

/// The sign of life a process sends to the supervisor from its main loop: when they stop, the
/// loop has stopped (Q8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heartbeat {
    pub publisher: String,
    pub pid: u32,
    /// From 1, by one, for each heartbeat of this run.
    pub seq: u64,
    /// When it was sent, on `CLOCK_BOOTTIME`, in nanoseconds.
    pub at_ns: u64,
    /// The period the supervisor can expect, in nanoseconds.
    pub period_ns: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn roundtrip(message: Message) {
        let line = message.to_line();
        assert_eq!(line.last(), Some(&b'\n'));
        assert!(!line[..line.len() - 1].contains(&b'\n'), "one line");
        assert_eq!(Message::parse(&line[..line.len() - 1]).unwrap(), message);
    }

    #[test]
    fn every_message_goes_through_a_line_and_back() {
        roundtrip(Message::Hello(Hello {
            protocol: crate::PROTOCOL,
            peer: "liaison".into(),
            software: "0.1.0".into(),
            instance: Some(42),
            actions: vec![ActionInfo {
                name: "mount.read_state".into(),
                judged: Judged::Readback,
            }],
        }));
        roundtrip(Message::Subscribe(Subscribe {
            states: true,
            events: true,
            since: Some(3),
        }));
        roundtrip(Message::Request(Request {
            id: 7,
            action: "mount.identify".into(),
            args: Value::Null,
        }));
        roundtrip(Message::Response(Response {
            id: Some(7),
            outcome: Outcome::Refused {
                reason: Reason::MountMute,
                detail: "silent".into(),
            },
            waited_ns: Some(1),
            ran_ns: None,
            judged_on: Some(Readback {
                reading: 9,
                at_ns: 10,
            }),
        }));
        roundtrip(Message::Response(Response {
            id: None,
            outcome: Outcome::Accepted {
                result: json!({"a": 1}),
            },
            waited_ns: None,
            ran_ns: None,
            judged_on: None,
        }));
        roundtrip(Message::State(State {
            publisher: "liaison".into(),
            seq: 1,
            at_ns: 2,
            body: json!({"x": true}),
        }));
        roundtrip(Message::Event(Event {
            publisher: "liaison".into(),
            seq: 1,
            at_ns: 2,
            kind: "session_opened".into(),
            body: Value::Null,
        }));
        roundtrip(Message::Gap(Gap {
            publisher: "liaison".into(),
            since: 1,
            first_kept: 5,
        }));
        roundtrip(Message::Goodbye(Goodbye {
            reason: Reason::IncompatibleVersion,
            detail: String::new(),
        }));
        roundtrip(Message::Heartbeat(Heartbeat {
            publisher: "liaison".into(),
            pid: 1,
            seq: 2,
            at_ns: 3,
            period_ns: 4,
        }));
    }

    #[test]
    fn the_wire_form_is_the_documented_one() {
        let request = br#"{"type":"request","id":3,"action":"mount.read_site"}"#;
        assert_eq!(
            Message::parse(request).unwrap(),
            Message::Request(Request {
                id: 3,
                action: "mount.read_site".into(),
                args: Value::Null,
            })
        );
        let response = Message::Response(Response {
            id: Some(3),
            outcome: Outcome::Refused {
                reason: Reason::UnknownAction,
                detail: String::new(),
            },
            waited_ns: None,
            ran_ns: None,
            judged_on: None,
        });
        assert_eq!(
            String::from_utf8(response.to_line()).unwrap(),
            "{\"type\":\"response\",\"id\":3,\"outcome\":{\"refused\":{\"reason\":\"unknown_action\",\"detail\":\"\"}}}\n"
        );
    }

    #[test]
    fn a_field_a_peer_does_not_know_is_ignored() {
        let line = br#"{"type":"subscribe","states":true,"colour":"red"}"#;
        assert_eq!(
            Message::parse(line).unwrap(),
            Message::Subscribe(Subscribe {
                states: true,
                events: false,
                since: None,
            })
        );
    }

    #[test]
    fn a_type_a_peer_does_not_know_is_told_apart_from_a_malformed_line() {
        assert_eq!(
            Message::parse(br#"{"type":"teleport","to":"Vega"}"#),
            Err(ParseError::UnknownType("teleport".into()))
        );
        assert!(matches!(
            Message::parse(b"not json"),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            Message::parse(br#"{"type":"request","id":"seven"}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(
            Message::parse(br#"{"id":3}"#),
            Err(ParseError::Malformed(_))
        ));
    }
}
