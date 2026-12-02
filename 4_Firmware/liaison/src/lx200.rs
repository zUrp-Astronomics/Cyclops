// SOURCE: cyclops — 4_Firmware/liaison/src/lx200.rs, the reply form of any frame of the hand controller
// AUTHOR: engineer
// DATE: 2026-10-17 (the frames the table does not know, tested: 2026-10-19, #252)
// STATUS: active

//! **The reply form of a frame**, as TeenAstro's own table gives it: `getReplyType`
//! (`libraries/TeenAstroCommandDef/src/CommandMeta.h` at `efe66bd`, the copy under
//! `4_Firmware/shc_cyclops_teenastro/upstream/`), ported line by line. The relay reads the reply
//! of a relayed frame in this form (CT § 2.4), as the relay of #82 did (the INDI driver's,
//! `4_Firmware/indi_cyclops_teenastro/src/relay.cpp`, `serve`, at commit `8b1c9f1`: the driver was
//! removed by #364): nothing, one character, or a
//! string ended by `#`. A frame the table calls invalid is sent all the same, without waiting for a
//! reply (the relay passes everything but what its guards stop, CT § 0).

/// What a frame's reply is (`CMDREPLY`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyForm {
    /// `CMDR_NO`: no reply.
    No,
    /// `CMDR_SHORT`: one character.
    Short,
    /// `CMDR_SHORT_BOOL`: one character, `0` or `1`.
    ShortBool,
    /// `CMDR_LONG`: a string ended by `#`.
    Long,
    /// `CMDR_INVALID`: the table does not know it.
    Invalid,
}

/// The ACK command: the byte 0x06 alone (`Cmd::ACK`).
pub const ACK: u8 = 0x06;

/// `getReplyType(command)`, for a whole frame, from `:` to `#` (or the lone ACK).
pub fn reply_form(frame: &[u8]) -> ReplyForm {
    if frame == [ACK] {
        return ReplyForm::Short;
    }
    if frame.first() != Some(&b':') {
        return ReplyForm::Invalid;
    }
    // The C code reads command[1] to command[3], up to the string's NUL: `strchr(set, 0)` finds the
    // set's own terminator, so a NUL matches every set. `at` gives 0 past the frame's end and
    // `among` takes 0 as found, as `strchr` does.
    let at = |i: usize| frame.get(i).copied().unwrap_or(0);
    let among = |c: u8, set: &[u8]| c == 0 || set.contains(&c);
    let c2 = at(2);
    match at(1) {
        b'A' => {
            if frame == b":A0,3#" || frame == b":A*,3#" {
                ReplyForm::No
            } else if among(c2, b"*0123456789PCWAB") {
                ReplyForm::ShortBool
            } else if among(c2, b"E") {
                ReplyForm::Long
            } else {
                ReplyForm::Invalid
            }
        }
        b'B' if among(c2, b"+-") => ReplyForm::No,
        b'C' if among(c2, b"AMU") => ReplyForm::Long,
        b'C' if among(c2, b"S") => ReplyForm::No,
        b'D' if among(c2, b"#") => ReplyForm::Long,
        b'E' => {
            if among(c2, b"ACD") {
                ReplyForm::Long
            } else if c2 == b'M' && among(at(3), b"ASUQ") {
                ReplyForm::Short
            } else if c2 == b'W' && (at(3) == b'1' || at(3) == b'0') {
                ReplyForm::ShortBool
            } else {
                ReplyForm::Invalid
            }
        }
        b'F' => {
            if among(c2, b"+-gGPQsS$!") {
                ReplyForm::No
            } else if among(c2, b"OoIi:012345678cCmrW") {
                ReplyForm::ShortBool
            } else if among(c2, b"x?~MVAa") {
                ReplyForm::Long
            } else {
                ReplyForm::Invalid
            }
        }
        b'g' if among(c2, b"ts") => ReplyForm::ShortBool,
        b'G' if among(c2, b"AaCcDdefgGhLMNOPmnoRrSTtVXWZ") => ReplyForm::Long,
        b'h' if among(c2, b"BbCFOPQRS") => ReplyForm::ShortBool,
        b'M' => {
            if among(c2, b"ewnsg") {
                ReplyForm::No
            } else if among(c2, b"PSAUF?a") {
                ReplyForm::Short
            } else if among(c2, b"12@") {
                ReplyForm::ShortBool
            } else {
                ReplyForm::Invalid
            }
        }
        b'Q' if among(c2, b"#ewns") => ReplyForm::No,
        b'R' if among(c2, b"GCMS01234") => ReplyForm::No,
        b'S' if among(c2, b"!aBCedgGhLmMnNoOrtTUXz") => ReplyForm::ShortBool,
        b'T' => {
            if among(c2, b"R+-TSLQ") {
                ReplyForm::No
            } else if among(c2, b"ed012") {
                ReplyForm::ShortBool
            } else {
                ReplyForm::Invalid
            }
        }
        b'U' if among(c2, b"#") => ReplyForm::No,
        b'W' if among(c2, b"0123") => ReplyForm::No,
        b'W' if among(c2, b"?") => ReplyForm::Long,
        b'$' if among(c2, b"$!") => ReplyForm::No,
        b'$' if among(c2, b"X") => ReplyForm::ShortBool,
        _ => ReplyForm::Invalid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_forms_are_upstreams() {
        use ReplyForm::*;
        // Each line of CommandMeta.h, one frame at least, with what the hand controller sends.
        for (frame, form) in [
            (&b":A0,3#"[..], No),
            (b":AA#", ShortBool),
            (b":A0,r4#", ShortBool),
            (b":A2#", ShortBool),
            (b":AW#", ShortBool),
            (b":AE#", Long),
            (b":Ax#", Invalid),
            (b":B+#", No),
            (b":CM#", Long),
            (b":CA#", Long),
            (b":CU#", Long),
            (b":CS#", No),
            (b":D#", Long),
            (b":ED#", Long),
            (b":EMS#", Short),
            (b":EW1#", ShortBool),
            (b":F+#", No),
            (b":Fa#", Long),
            (b":F1#", ShortBool),
            (b":gt#", ShortBool),
            (b":GVP#", Long),
            (b":GXAS#", Long),
            (b":hP#", ShortBool),
            (b":hC#", ShortBool),
            (b":Mn#", No),
            (b":MS#", Short),
            (b":MA#", Short),
            (b":MU#", Short),
            (b":MF#", Short),
            (b":M@1#", ShortBool),
            (b":Q#", No),
            (b":Qn#", No),
            (b":R3#", No),
            (b":SrL1234#", ShortBool),
            (b":SXT2,1792094400#", ShortBool),
            (b":SB2#", ShortBool),
            (b":Te#", ShortBool),
            (b":Td#", ShortBool),
            (b":TQ#", No),
            (b":U#", No),
            (b":W1#", No),
            (b":W?#", Long),
            (b":$!#", No),
            (b":$X#", ShortBool),
            (b":r#", Invalid),
            (b":A+#", Invalid),
            (&[ACK][..], Short),
            (b"GVP#", Invalid),
            // The frames the table does not know, family by family (CT § 2.4): the relay sends
            // them without waiting for a reply, never for one that would not come. Each is the
            // case of a set of `getReplyType`, which a `:X?#` outside it must miss.
            (b":Dx#", Invalid),
            (b":EMx#", Invalid),
            (b":EXS#", Invalid),
            (b":EX1#", Invalid),
            (b":EW0#", ShortBool),
            (b":EW2#", Invalid),
            (b":gx#", Invalid),
            (b":Gx#", Invalid),
            (b":hx#", Invalid),
            (b":Sx#", Invalid),
            (b":Wx#", Invalid),
            (b":$x#", Invalid),
        ] {
            assert_eq!(
                reply_form(frame),
                form,
                "{}",
                String::from_utf8_lossy(frame)
            );
        }
    }
}
