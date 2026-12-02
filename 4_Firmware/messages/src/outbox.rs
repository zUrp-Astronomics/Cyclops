// SOURCE: cyclops — 4_Firmware/messages/src/outbox.rs, a subscriber's queue on the publisher's side
// AUTHOR: engineer
// DATE: 2026-10-17 (is_empty removed, no caller; the tests of the survivors: 2026-10-18, #183)
// STATUS: active

//! **Publishing never waits.** A publisher keeps one [`Outbox`] per client, and writes it to the
//! client's socket set non-blocking ([`Outbox::flush`]): what the socket does not take now stays
//! in the outbox, and the publisher goes on. The outbox is bounded:
//!
//! - **a state** is a last value: a state not yet started on the socket is replaced by the newer
//!   one, in place — a slow subscriber gets the latest state, never a backlog of old ones;
//! - **an event** is dropped when the outbox holds more than its soft limit — the subscriber sees
//!   the hole in the event numbers, and can ask « since n » again ([`crate::events`]);
//! - **a response, a hello, a gap, a goodbye** are kept up to the hard limit; beyond it the client
//!   reads nothing of what it asked, and the publisher closes it ([`Overflow`]).
//!
//! A line is never cut: a line partly written stays at the front until the socket takes its end,
//! and only lines not yet started are replaced or dropped.

use std::collections::VecDeque;
use std::io::{self, Write};

/// The bounds of an outbox, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Above it, events are dropped.
    pub soft: usize,
    /// Above it, an essential message does not fit: the client is to be closed.
    pub hard: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            soft: 64 * 1024,
            hard: 256 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    State,
    Event,
    Essential,
}

#[derive(Debug)]
struct Item {
    kind: Kind,
    line: Vec<u8>,
}

/// What became of a message pushed into the outbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    Queued,
    /// A state not yet started was replaced by this one.
    Replaced,
    /// Dropped: the subscriber is too slow.
    Dropped,
}

/// An essential message did not fit under the hard limit: the client does not read.
#[derive(Debug, PartialEq, Eq)]
pub struct Overflow;

/// What a flush left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flushed {
    /// Everything was written.
    Empty,
    /// The socket took what it could; the rest waits for the next flush.
    Pending,
}

/// One client's queue of lines.
#[derive(Debug)]
pub struct Outbox {
    queue: VecDeque<Item>,
    /// Bytes of the front line already written.
    written: usize,
    /// Bytes still to write.
    bytes: usize,
    limits: Limits,
    dropped: u64,
    replaced: u64,
}

impl Outbox {
    pub fn new(limits: Limits) -> Outbox {
        Outbox {
            queue: VecDeque::new(),
            written: 0,
            bytes: 0,
            limits,
            dropped: 0,
            replaced: 0,
        }
    }

    /// Queues a state, replacing a state not yet started.
    pub fn push_state(&mut self, line: Vec<u8>) -> Pushed {
        let started = if self.written > 0 { 1 } else { 0 };
        if let Some(item) = self
            .queue
            .iter_mut()
            .skip(started)
            .rev()
            .find(|item| item.kind == Kind::State)
        {
            self.bytes = self.bytes - item.line.len() + line.len();
            item.line = line;
            self.replaced += 1;
            return Pushed::Replaced;
        }
        self.push(Kind::State, line, self.limits.soft)
    }

    /// Queues an event, unless the outbox is above its soft limit.
    pub fn push_event(&mut self, line: Vec<u8>) -> Pushed {
        self.push(Kind::Event, line, self.limits.soft)
    }

    /// Queues a message the client must get (a response, a hello, a gap, a goodbye), up to the
    /// hard limit.
    pub fn push_essential(&mut self, line: Vec<u8>) -> Result<(), Overflow> {
        match self.push(Kind::Essential, line, self.limits.hard) {
            Pushed::Dropped => Err(Overflow),
            _ => Ok(()),
        }
    }

    fn push(&mut self, kind: Kind, line: Vec<u8>, limit: usize) -> Pushed {
        if self.bytes + line.len() > limit {
            self.dropped += 1;
            return Pushed::Dropped;
        }
        self.bytes += line.len();
        self.queue.push_back(Item { kind, line });
        Pushed::Queued
    }

    /// Writes what the writer takes now. The writer is a non-blocking socket: `WouldBlock` ends the
    /// flush, the rest stays. Any other error is the client's end: the caller closes it.
    pub fn flush(&mut self, writer: &mut impl Write) -> io::Result<Flushed> {
        while let Some(front) = self.queue.front() {
            match writer.write(&front.line[self.written..]) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(n) => {
                    self.written += n;
                    self.bytes -= n;
                    if self.written == front.line.len() {
                        self.queue.pop_front();
                        self.written = 0;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(Flushed::Pending),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(Flushed::Empty)
    }

    /// Bytes waiting.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Messages dropped since the outbox was made.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// States replaced by a newer one before being written.
    pub fn replaced(&self) -> u64 {
        self.replaced
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::{Line, LineDecoder};
    use crate::message::{Event, Message, State};

    fn event(seq: u64) -> Vec<u8> {
        Message::Event(Event {
            publisher: "test".into(),
            seq,
            at_ns: seq,
            kind: "tick".into(),
            body: serde_json::json!({ "padding": "x".repeat(200) }),
        })
        .to_line()
    }

    fn state(seq: u64) -> Vec<u8> {
        Message::State(State {
            publisher: "test".into(),
            seq,
            at_ns: seq,
            body: serde_json::Value::Null,
        })
        .to_line()
    }

    #[test]
    fn a_state_not_yet_started_is_replaced_by_the_newer_one() {
        let mut outbox = Outbox::new(Limits::default());
        assert_eq!(outbox.push_state(state(1)), Pushed::Queued);
        outbox.push_event(event(1));
        assert_eq!(outbox.push_state(state(2)), Pushed::Replaced);
        let mut sink = Vec::new();
        outbox.flush(&mut sink).unwrap();
        let mut decoder = LineDecoder::default();
        let seqs: Vec<String> = decoder
            .push(&sink)
            .into_iter()
            .map(|line| match line {
                Line::Whole(l) => match Message::parse(&l).unwrap() {
                    Message::State(s) => format!("state {}", s.seq),
                    Message::Event(e) => format!("event {}", e.seq),
                    other => panic!("{other:?}"),
                },
                Line::TooLong(_) => panic!(),
            })
            .collect();
        assert_eq!(seqs, ["state 2", "event 1"]);
    }

    #[test]
    fn an_essential_message_overflows_only_past_the_hard_limit() {
        let mut outbox = Outbox::new(Limits {
            soft: 100,
            hard: 1000,
        });
        assert_eq!(outbox.push_event(vec![b'x'; 150]), Pushed::Dropped);
        assert_eq!(outbox.push_essential(vec![b'x'; 600]), Ok(()));
        assert_eq!(outbox.push_essential(vec![b'x'; 600]), Err(Overflow));
    }

    /// A writer that takes three bytes, then would block.
    struct Trickle(Vec<u8>, usize);
    impl Write for Trickle {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.1 == 0 {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            let n = buf.len().min(self.1);
            self.1 -= n;
            self.0.extend_from_slice(&buf[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_line_partly_written_is_never_replaced() {
        let mut outbox = Outbox::new(Limits::default());
        outbox.push_state(b"state-one\n".to_vec());
        let mut w = Trickle(Vec::new(), 3);
        assert_eq!(outbox.flush(&mut w).unwrap(), Flushed::Pending);
        assert_eq!(outbox.push_state(b"state-two\n".to_vec()), Pushed::Queued);
        w.1 = usize::MAX;
        assert_eq!(outbox.flush(&mut w).unwrap(), Flushed::Empty);
        assert_eq!(w.0, b"state-one\nstate-two\n");
    }

    #[test]
    fn a_line_that_brings_the_outbox_exactly_to_its_limit_is_queued() {
        let mut outbox = Outbox::new(Limits {
            soft: 100,
            hard: 1000,
        });
        assert_eq!(outbox.push_event(vec![b'x'; 60]), Pushed::Queued);
        assert_eq!(outbox.push_event(vec![b'x'; 40]), Pushed::Queued);
        assert_eq!(outbox.bytes(), 100);
        assert_eq!(outbox.push_event(vec![b'x'; 1]), Pushed::Dropped);
        assert_eq!((outbox.bytes(), outbox.dropped()), (100, 1));
    }

    #[test]
    fn the_bytes_are_counted_exactly_and_a_flushed_outbox_takes_its_limit_again() {
        let mut outbox = Outbox::new(Limits {
            soft: 100,
            hard: 1000,
        });
        outbox.push_event(vec![b'x'; 70]);
        outbox.push_event(vec![b'y'; 30]);
        let mut w = Trickle(Vec::new(), 45);
        assert_eq!(outbox.flush(&mut w).unwrap(), Flushed::Pending);
        assert_eq!(outbox.bytes(), 55, "100 pushed, 45 written");
        w.1 = usize::MAX;
        assert_eq!(outbox.flush(&mut w).unwrap(), Flushed::Empty);
        assert_eq!(outbox.bytes(), 0);
        assert_eq!(outbox.push_event(vec![b'z'; 100]), Pushed::Queued);
        assert_eq!(outbox.bytes(), 100);
    }

    #[test]
    fn each_state_pushed_over_one_not_yet_started_is_counted_once() {
        let mut outbox = Outbox::new(Limits::default());
        for seq in 1..=4 {
            outbox.push_state(state(seq));
        }
        assert_eq!(outbox.replaced(), 3);
        assert_eq!(outbox.bytes(), state(4).len());
    }

    /// A writer whose `write` returns `first` on its first call (an error, or `Ok(0)`), then takes
    /// everything. Called again after an outcome the flush should have returned on, it panics:
    /// the test fails named, it does not hang.
    struct Failing {
        first: Option<io::Result<usize>>,
        calls: usize,
        taken: Vec<u8>,
        again_after_error: bool,
    }
    impl Write for Failing {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.calls += 1;
            if let Some(first) = self.first.take() {
                return first;
            }
            assert!(
                self.again_after_error,
                "flush wrote again after an error that ends the client"
            );
            self.taken.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_writer_that_fails_for_good_ends_the_client_without_a_retry() {
        let mut outbox = Outbox::new(Limits::default());
        outbox.push_event(b"line\n".to_vec());
        let mut w = Failing {
            first: Some(Err(io::ErrorKind::BrokenPipe.into())),
            calls: 0,
            taken: Vec::new(),
            again_after_error: false,
        };
        let e = outbox.flush(&mut w).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
        assert_eq!(w.calls, 1);
    }

    #[test]
    fn a_writer_that_takes_nothing_ends_the_client_without_a_retry() {
        // `Ok(0)` on a non-empty buffer: the peer takes no byte, and never will. Without its arm
        // the front line's `written` would not move and the flush would loop on it for ever.
        let mut outbox = Outbox::new(Limits::default());
        outbox.push_event(b"line\n".to_vec());
        let mut w = Failing {
            first: Some(Ok(0)),
            calls: 0,
            taken: Vec::new(),
            again_after_error: false,
        };
        let e = outbox.flush(&mut w).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::WriteZero);
        assert_eq!(w.calls, 1);
        assert_eq!(outbox.bytes(), 5, "the line stays, unwritten");
    }

    #[test]
    fn a_write_interrupted_once_is_tried_again_and_takes_the_line() {
        let mut outbox = Outbox::new(Limits::default());
        outbox.push_event(b"line\n".to_vec());
        let mut w = Failing {
            first: Some(Err(io::ErrorKind::Interrupted.into())),
            calls: 0,
            taken: Vec::new(),
            again_after_error: true,
        };
        assert_eq!(outbox.flush(&mut w).unwrap(), Flushed::Empty);
        assert_eq!((w.calls, w.taken.as_slice()), (2, &b"line\n"[..]));
        assert_eq!(outbox.bytes(), 0);
    }
}
