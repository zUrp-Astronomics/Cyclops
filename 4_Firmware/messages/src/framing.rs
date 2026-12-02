// SOURCE: cyclops — 4_Firmware/messages/src/framing.rs, one message per line
// AUTHOR: engineer
// DATE: 2026-10-17 (write_message removed, no caller; a last line without its newline: 2026-10-18,
// #183)
// STATUS: active

//! The framing: one JSON object per line, `\n` at its end, UTF-8. A line is at most
//! [`MAX_LINE`] bytes; a longer one is skipped whole, and said so, so that a peer that sends
//! garbage cannot make the other grow without bound.
//!
//! [`LineDecoder`] takes bytes as they come (a non-blocking socket gives any number) and gives back
//! whole lines; [`crate::Message::parse`] reads each. The crate has no blocking reader: every
//! reader of its production code goes through the decoder, and its limit.

/// The longest line, `\n` excluded.
pub const MAX_LINE: usize = 1 << 20;

/// What the decoder found.
#[derive(Debug, PartialEq)]
pub enum Line {
    /// A whole line, without its `\n`.
    Whole(Vec<u8>),
    /// A line longer than the limit, skipped: its first bytes are given for the journal.
    TooLong(Vec<u8>),
}

/// Gathers bytes into lines.
#[derive(Debug)]
pub struct LineDecoder {
    buffer: Vec<u8>,
    limit: usize,
    /// Skipping a line that grew past the limit, up to its `\n`.
    skipping: bool,
}

impl Default for LineDecoder {
    fn default() -> Self {
        LineDecoder::new(MAX_LINE)
    }
}

impl LineDecoder {
    /// A decoder whose lines are at most `limit` bytes.
    pub fn new(limit: usize) -> LineDecoder {
        LineDecoder {
            buffer: Vec::new(),
            limit,
            skipping: false,
        }
    }

    /// Adds `bytes`, and returns the lines they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Line> {
        let mut lines = Vec::new();
        for &b in bytes {
            if b == b'\n' {
                if self.skipping {
                    self.skipping = false;
                } else {
                    lines.push(Line::Whole(std::mem::take(&mut self.buffer)));
                }
                continue;
            }
            if self.skipping {
                continue;
            }
            if self.buffer.len() == self.limit {
                let mut head = std::mem::take(&mut self.buffer);
                head.truncate(64);
                lines.push(Line::TooLong(head));
                self.skipping = true;
                continue;
            }
            self.buffer.push(b);
        }
        lines
    }

    /// Bytes of an unfinished line.
    pub fn pending(&self) -> usize {
        self.buffer.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_out_whole_whatever_the_cut_of_the_bytes() {
        let mut d = LineDecoder::new(100);
        assert!(d.push(b"{\"a\"").is_empty());
        assert_eq!(
            d.push(b":1}\n{}\n{\"b\""),
            vec![
                Line::Whole(b"{\"a\":1}".to_vec()),
                Line::Whole(b"{}".to_vec())
            ]
        );
        assert_eq!(d.pending(), 4);
        assert_eq!(d.push(b"}\n"), vec![Line::Whole(b"{\"b\"}".to_vec())]);
    }

    #[test]
    fn a_line_past_the_limit_is_skipped_to_its_end_and_said_so() {
        let mut d = LineDecoder::new(8);
        let lines = d.push(b"0123456789abcdef\nok\n");
        assert_eq!(
            lines,
            vec![
                Line::TooLong(b"01234567".to_vec()),
                Line::Whole(b"ok".to_vec())
            ]
        );
    }
}
