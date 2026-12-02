// SOURCE: cyclops — 4_Firmware/lx200/src/frame.rs, the reading of the frames of one connection
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! How the server cuts a connection's bytes into frames: as the board and its Wi-Fi relay do
//! (`MU/CommandSerial.cpp:29-62`, `WF/TeenAstroWifi.cpp:883-916`), with the tolerances of E8 § 5.1.
//!
//! - Spaces, CR and LF are dropped wherever they are (as on the board: `:Sr 05:34:32#` reads
//!   `Sr05:34:32`).
//! - `0x06` (ACK) outside a frame is a command; inside one, it is dropped.
//! - Outside a frame, the bytes before `:` are skipped (as the Wi-Fi relay does; the board would
//!   drop the whole frame), and a lone `#` is ignored — but both are reported: they are signs of
//!   the client (Stellarium's `#` before each read).
//! - A frame is `:` … `#`; plural frames in one packet, one frame over several packets: the reader
//!   keeps its state between calls.
//! - A frame longer than [`MAX_FRAME`] bytes, `:` and `#` included, is dropped without reply. The
//!   board's 27 bytes are the board's (`MU/CommandConstants.h:19`): this server passes nothing on.

/// The longest frame read, `:` and `#` included.
pub const MAX_FRAME: usize = 64;

/// What the reader makes of a byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// `0x06` outside a frame.
    Ack,
    /// A frame's content, between `:` and `#`, spaces, CR and LF removed.
    Frame(Vec<u8>),
    /// A `#` outside a frame.
    LoneHash,
    /// Another byte outside a frame, skipped.
    Skipped(u8),
    /// The end of a frame longer than [`MAX_FRAME`]: dropped.
    TooLong,
}

/// The reader of one connection.
#[derive(Debug, Default)]
pub struct FrameReader {
    in_frame: bool,
    content: Vec<u8>,
    too_long: bool,
}

impl FrameReader {
    pub fn new() -> FrameReader {
        FrameReader::default()
    }

    /// Reads one byte; returns what it completes, if anything.
    pub fn push(&mut self, byte: u8) -> Option<Event> {
        if matches!(byte, b' ' | b'\r' | b'\n') {
            return None;
        }
        if !self.in_frame {
            return match byte {
                0x06 => Some(Event::Ack),
                b':' => {
                    self.in_frame = true;
                    self.content.clear();
                    self.too_long = false;
                    None
                }
                b'#' => Some(Event::LoneHash),
                other => Some(Event::Skipped(other)),
            };
        }
        match byte {
            0x06 => None,
            b'#' => {
                self.in_frame = false;
                if self.too_long {
                    self.too_long = false;
                    self.content.clear();
                    Some(Event::TooLong)
                } else {
                    Some(Event::Frame(std::mem::take(&mut self.content)))
                }
            }
            other => {
                // `:` and `#` around the content count in the frame's length.
                if self.content.len() + 2 >= MAX_FRAME {
                    self.too_long = true;
                    self.content.clear();
                } else if !self.too_long {
                    self.content.push(other);
                }
                None
            }
        }
    }

    /// Reads bytes; returns the events in order.
    pub fn read(&mut self, bytes: &[u8]) -> Vec<Event> {
        bytes.iter().filter_map(|&b| self.push(b)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(s: &[u8]) -> Event {
        Event::Frame(s.to_vec())
    }

    #[test]
    fn stellarium_packets_are_cut_into_its_frames() {
        let mut r = FrameReader::new();
        assert_eq!(
            r.read(b"#:Q#:Sr05:34:32#"),
            vec![Event::LoneHash, frame(b"Q"), frame(b"Sr05:34:32")]
        );
        assert_eq!(r.read(b":Sd+22\xdf00"), vec![]);
        assert_eq!(r.read(b":52#"), vec![frame(b"Sd+22\xdf00:52")]);
    }

    #[test]
    fn spaces_line_ends_and_acks_inside_frames_are_dropped() {
        let mut r = FrameReader::new();
        assert_eq!(
            r.read(b"\x06\r\n:Sr 05:34\x06:32#xy:GR#"),
            vec![
                Event::Ack,
                frame(b"Sr05:34:32"),
                Event::Skipped(b'x'),
                Event::Skipped(b'y'),
                frame(b"GR")
            ]
        );
    }

    #[test]
    fn a_frame_longer_than_the_limit_is_dropped_and_the_next_one_read() {
        let mut r = FrameReader::new();
        let mut long = vec![b':'];
        long.extend(std::iter::repeat_n(b'G', 98));
        long.push(b'#');
        assert_eq!(r.read(&long), vec![Event::TooLong]);
        assert_eq!(r.read(b":GR#"), vec![frame(b"GR")]);
        // At the limit exactly, the frame is read.
        let mut edge = vec![b':'];
        edge.extend(std::iter::repeat_n(b'G', MAX_FRAME - 2));
        edge.push(b'#');
        assert_eq!(r.read(&edge), vec![frame(&edge[1..MAX_FRAME - 1])]);
    }
}
