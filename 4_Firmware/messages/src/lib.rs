// SOURCE: cyclops — 4_Firmware/messages/src/lib.rs, the messages of Cyclops's processes
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! `cyclops-messages`: what Cyclops's processes say to each other on their local sockets, and
//! what a publisher needs so that publishing never waits.
//!
//! Cyclops is a set of isolated processes; each owns a resource or a state, publishes what it
//! knows to whoever listens, and waits for nobody (the workshop's `plans/architecture-processus.md`,
//! « Les frontières » and « Suite donnée à la relecture (#133) »). This crate is the common part of
//! their contracts. It imposes no runtime: std only, usable from a plain loop, a thread, or an
//! async runtime (Q7 of the same note).
//!
//! - [`version`]: the protocol's version, carried by the [`message::Hello`] each peer sends first
//!   (étude E9 § 5.1); a peer of another major version is refused with a reason.
//! - [`message`]: the messages — the `hello`, a **state** published as its last value, an
//!   **event** numbered by its publisher, an operation **request** and its **response** (always
//!   one), the **gap** a subscriber is told of, the **goodbye**, the **heartbeat** (sign of life
//!   for the supervisor). Actions are names: adding one changes neither the format nor the
//!   existing clients; an unknown one is refused (`unknown_action`).
//! - [`reason`]: **the single table of reasons** (étude E9 § 5.4, extended): every refusal of
//!   every process takes its reason from it, with the text of the HAT and the phrase of the panel.
//! - [`framing`]: one JSON object per line, and the incremental reader of those lines.
//! - [`outbox`]: a subscriber's queue on the publisher's side, bounded, on a non-blocking socket:
//!   a slow or dead subscriber loses messages, it never blocks the publisher.
//! - [`events`]: the publisher's last N events, and « since n » for a subscriber that comes back.
//! - [`heartbeat`]: the sign of life sent to the supervisor from the publisher's main loop.
//! - [`liaison`]: the liaison's own vocabulary — its state, its actions, its events
//!   (`7_Docs/contrat-socket-liaison.md`).
//!
//! The README beside this crate says how the pieces fit, and what a new publisher takes from it.

pub mod events;
pub mod framing;
pub mod heartbeat;
pub mod liaison;
pub mod message;
pub mod outbox;
pub mod reason;
pub mod version;

pub use message::{
    ActionInfo, Event, Gap, Goodbye, Heartbeat, Hello, Judged, Message, Outcome, Readback, Request,
    Response, State, Subscribe,
};
pub use reason::Reason;
pub use version::{PROTOCOL, Version};
