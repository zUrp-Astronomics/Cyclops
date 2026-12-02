// SOURCE: cyclops — 4_Firmware/liaison/src/lane.rs, the frames of the user's lane the liaison sends today
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! **The user's lane** (CT § 13.1): a closed table action → frames, which the liaison builds
//! itself; no client ever sends one. 1c lays **its `move stop` line**, emitted inside the
//! liaison by its own guards — the hand controller cut in the middle of a move (proposition 10), a
//! move found orphaned at the opening (proposition 11) [architect, 2026-10-17]. 1d will expose the
//! lane on the socket (`move` start, renew, stop; `rate.set`), and add its frames here.
//!
//! [`LaneFrame`] is, as [`crate::frame::Frame`], a type with no way to build it from arbitrary
//! bytes: today the four `:Q<d>#` and `:Q#`, none of which replies (`Command.cpp:115`).

/// A direction of a move by hand (`:M<d>#`, `:Q<d>#`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    N,
    S,
    E,
    W,
}

impl Direction {
    pub const ALL: [Direction; 4] = [Direction::N, Direction::S, Direction::E, Direction::W];

    /// From its letter, `n`, `s`, `e`, `w`.
    pub fn from_letter(c: u8) -> Option<Direction> {
        match c {
            b'n' => Some(Direction::N),
            b's' => Some(Direction::S),
            b'e' => Some(Direction::E),
            b'w' => Some(Direction::W),
            _ => None,
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            Direction::N => "n",
            Direction::S => "s",
            Direction::E => "e",
            Direction::W => "w",
        }
    }

    /// The axis it moves: 1 for `e` and `w` (the azimuth in alt-az), 2 for `n` and `s`
    /// (`Command_M.cpp:158-180`). `:Q<d>#` stops the axis, whichever its direction
    /// (`Command_Q.cpp:20-29`).
    pub fn axis(self) -> u8 {
        match self {
            Direction::E | Direction::W => 1,
            Direction::N | Direction::S => 2,
        }
    }
}

/// A frame of the lane's table that the liaison may send today: the `move stop` line's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneFrame {
    /// `:Qn#`, `:Qs#`, `:Qe#`, `:Qw#`: the axis brakes; ignored parked or in a goto, without effect
    /// on an axis at rest (`Command_Q.cpp:20-29` ; `MountMove.cpp:30-37`).
    Stop(Direction),
    /// `:Q#`: out of a goto, both axes stop and the tracking stays; **in a goto, the goto is
    /// abandoned, and during the arrival wait a stop is left pending** (constat 27): never sent on
    /// a goto read (CT § 13.1).
    StopAll,
}

impl LaneFrame {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            LaneFrame::Stop(Direction::N) => b":Qn#",
            LaneFrame::Stop(Direction::S) => b":Qs#",
            LaneFrame::Stop(Direction::E) => b":Qe#",
            LaneFrame::Stop(Direction::W) => b":Qw#",
            LaneFrame::StopAll => b":Q#",
        }
    }

    pub fn text(self) -> &'static str {
        std::str::from_utf8(self.bytes()).unwrap_or("?")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lx200::{ReplyForm, reply_form};

    #[test]
    fn the_stop_lines_frames_are_the_tables_and_reply_nothing() {
        let texts: Vec<&str> = Direction::ALL
            .iter()
            .map(|d| LaneFrame::Stop(*d).text())
            .chain([LaneFrame::StopAll.text()])
            .collect();
        assert_eq!(texts, [":Qn#", ":Qs#", ":Qe#", ":Qw#", ":Q#"]);
        for t in texts {
            assert_eq!(reply_form(t.as_bytes()), ReplyForm::No);
        }
    }
}
