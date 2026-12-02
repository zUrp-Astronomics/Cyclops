// SOURCE: cyclops — 4_Firmware/messages/src/events.rs, the publisher's numbered events
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! **Events are numbered** by their publisher, from 1, and the publisher keeps the last N
//! (Q2 of the architecture note). A subscriber that comes back asks « since n », the last number
//! it has: it gets again what it missed, within the N kept; if some were dropped meanwhile, it is
//! told so first ([`crate::Gap`]). A process that restarts starts again from 1, with a new
//! instance in its `hello`: it does not replay its history.

use std::collections::VecDeque;

use serde_json::Value;

use crate::message::{Event, Gap};

/// The last events of a publisher.
#[derive(Debug)]
pub struct EventLog {
    publisher: String,
    kept: VecDeque<Event>,
    capacity: usize,
    next: u64,
}

/// What a subscriber gets for « since n ».
#[derive(Debug, PartialEq)]
pub struct Since {
    /// Set when events after `n` are no longer kept.
    pub gap: Option<Gap>,
    /// The kept events after `n`, in order.
    pub events: Vec<Event>,
}

impl EventLog {
    /// A log that keeps the last `capacity` events (at least one).
    pub fn new(publisher: &str, capacity: usize) -> EventLog {
        EventLog {
            publisher: publisher.to_string(),
            kept: VecDeque::new(),
            capacity: capacity.max(1),
            next: 1,
        }
    }

    /// Records an event, and returns it, numbered.
    pub fn push(&mut self, at_ns: u64, kind: &str, body: Value) -> Event {
        let event = Event {
            publisher: self.publisher.clone(),
            seq: self.next,
            at_ns,
            kind: kind.to_string(),
            body,
        };
        self.next += 1;
        if self.kept.len() == self.capacity {
            self.kept.pop_front();
        }
        self.kept.push_back(event.clone());
        event
    }

    /// The number of the last event, 0 before the first.
    pub fn last(&self) -> u64 {
        self.next - 1
    }

    /// The events after `n`. Events `n + 1` to `first_kept - 1` lost make a gap; an `n` at or past
    /// the last number, `u64::MAX` included, gets no event and no gap: nothing after it was lost.
    pub fn since(&self, n: u64) -> Since {
        let first_kept = self.kept.front().map_or(self.next, |e| e.seq);
        // `first_kept` is at least 1: its predecessor is the last number lost, or 0.
        let gap = (n < first_kept.saturating_sub(1)).then(|| Gap {
            publisher: self.publisher.clone(),
            since: n,
            first_kept,
        });
        Since {
            gap,
            events: self.kept.iter().filter(|e| e.seq > n).cloned().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subscriber_that_comes_back_gets_what_it_missed() {
        let mut log = EventLog::new("liaison", 10);
        for i in 0..5 {
            log.push(i, "tick", Value::Null);
        }
        let since = log.since(3);
        assert_eq!(since.gap, None);
        assert_eq!(
            since.events.iter().map(|e| e.seq).collect::<Vec<_>>(),
            [4, 5]
        );
        assert!(log.since(5).events.is_empty());
    }

    #[test]
    fn beyond_the_n_kept_it_is_told_of_the_gap() {
        let mut log = EventLog::new("liaison", 3);
        for i in 0..10 {
            log.push(i, "tick", Value::Null);
        }
        let since = log.since(2);
        assert_eq!(
            since.gap,
            Some(Gap {
                publisher: "liaison".into(),
                since: 2,
                first_kept: 8
            })
        );
        assert_eq!(
            since.events.iter().map(|e| e.seq).collect::<Vec<_>>(),
            [8, 9, 10]
        );
        // Right at the edge: nothing lost.
        assert_eq!(log.since(7).gap, None);
    }

    #[test]
    fn a_since_past_the_last_number_gets_nothing_and_no_gap() {
        let mut log = EventLog::new("liaison", 3);
        // Before the first event, whatever the number.
        for n in [0, 1, u64::MAX] {
            assert_eq!(
                log.since(n),
                Since {
                    gap: None,
                    events: Vec::new()
                }
            );
        }
        for i in 0..10 {
            log.push(i, "tick", Value::Null);
        }
        // Events 1 to 7 are dropped; asking past 10, or at the very end of the numbers, loses none.
        for n in [10, 11, 1_000, u64::MAX - 1, u64::MAX] {
            assert_eq!(
                log.since(n),
                Since {
                    gap: None,
                    events: Vec::new()
                },
                "since {n}"
            );
        }
    }
}
