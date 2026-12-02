// SOURCE: cyclops — 4_Firmware/liaison/src/frame.rs, the frames the liaison may send
// AUTHOR: engineer
// DATE: 2026-10-17 (the writing frames of the rate offset: 2026-10-18, #163; the forms of :GVP# and :Ggf#, tested: 2026-10-19, #252; H1, 1.6.11 or 1.6.12: 2026-10-18, #205, carried onto main 2026-10-21, #305)
// STATUS: active

//! **The frames the liaison may send, as a type.** Nothing reaches the board from the liaison
//! that is not a [`Frame`]; there is no way to make one from arbitrary bytes. The lone `#` of the
//! opening (D5) is not a command, and is written by the opening alone.
//!
//! [`Frame`] holds **the readings of the closed set** (CT § 3): what the opening, the reading of
//! the state, the operations of #142 and the reading of the commissioning send. **The writing
//! frames of the closed set** are [`WriteFrame`], each in its canonical form (CT § 4), built by
//! the liaison alone from a value, never from text: today `:SXRr,<hex16>#` and `:SXRd,<hex16>#`,
//! the rate offset (#163, K4; CT §§ 4.9, 4.10). The others enter it with the operations that send them (points 3 and 5 of the
//! daemon's plan), with the guard of intent (CT § 8: never `:A0,r<n>#` nor `:AB#` to re-align): an
//! operation says which frames its intent allows. The relay of the hand
//! controller (1c) and the user's lane do not go through this type: their frames are the
//! hand controller's, or those of the lane's table (CT § 13.1, [`crate::lane::LaneFrame`]).

/// A reading of the closed set (CT § 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Frame {
    /// `:GVP#`: the product, `TeenAstro#`.
    Gvp,
    /// `:GVN#`: the version, `1.6.11#` or `1.6.12#` (CT H1).
    Gvn,
    /// `:GXAS#`: the state, 136 base64 characters and `#` (CT § 5).
    Gxas,
    /// `:Gtf#`: the latitude, `sDD*MM:SS#`.
    Gtf,
    /// `:Ggf#`: the longitude, `sDDD*MM:SS#`, west positive.
    Ggf,
    /// `:GXrg#`: the refraction for the goto, `y#` or `n#`.
    Gxrg,
    /// `:GXrt#`: the refraction for the tracking, `y#` or `n#`.
    Gxrt,
    /// `:GXEO#`: the encoders' re-sync mode, a digit 0 to 7 and `#`.
    Gxeo,
    /// `:GXAn#`: the stars of the model, a digit 0 to 9 and `#`.
    Gxan,
    /// `:GXAr#`: the model's RMS, a `%f` number and `#`, 14 characters at most.
    Gxar,
    /// `:GXAf#`: the terms the fit resolved, three of `C`/`-`, `P`/`-`, `I`/`-`, and `#`.
    Gxaf,
    /// `:GVb#`: `AxisDriver`, the driver the firmware is compiled for, `%d#`: −1 to 4 (CT § 3.1;
    /// the hardware floor of the commissioning, `7_Docs/contrat-mise-en-service.md` § 2.1).
    Gvb,
    /// `:GVB#`: the board the firmware is compiled for, `%d#`: 220 to 260 (CT § 3.1).
    GvB,
    /// `:GXCS#`: the configuration of both motors in one packet, 120 base64 characters and `#`
    /// (CT § 3.1; [`crate::gxcs::Gxcs`]): the commissioning's microsteps and the configuration the
    /// liaison publishes, from one reading. `:GXMMR#` and `:GXMMD#`, which read the exponents one
    /// by one, are not sent.
    Gxcs,
}

/// The bound of the rate offset in RA, `‹borne›` for ρ (CT § 4.9): the product's value
/// [architect, 2026-10-17, E11-4], not a setting.
pub const RA_RATE_BOUND: f64 = 1.0;
/// `‹borne›` for δ, arcseconds per sidereal second (CT §§ 4.9, 4.10).
pub const DEC_RATE_BOUND: f64 = 15.0;

/// A value of `:SXRr` or `:SXRd` **in canonical form** (CT § 4.9): a finite `double` whose byte 0
/// — its 8 least significant bits, the first of its little-endian bytes — is 0xff when it is not
/// zero, all zero when it is. A frame cut in its digits then reads, by the board's fallback
/// `strtod`, a text that starts with `f` or `0`: zero, never another value (CT § 2.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rate(u64);

impl Rate {
    /// Zero: the 16 digits are `0`.
    pub const ZERO: Rate = Rate(0);
    /// **The signature** (CT § 4.10): the least non-zero canonical value, bytes `ff 00 … 00`,
    /// 255 × 2^-1074. Posed in place of δ = 0 during a holding: every δ Cyclops poses then has its
    /// byte 0 at 0xff, which an opening after a restart of the Pi recognises.
    pub const SIGNATURE: Rate = Rate(0xff);

    /// `v` in canonical form; none when it is not finite. ±0 is [`Rate::ZERO`].
    pub fn canonical(v: f64) -> Option<Rate> {
        if !v.is_finite() {
            return None;
        }
        if v == 0.0 {
            return Some(Rate::ZERO);
        }
        Some(Rate(v.to_bits() | 0xff))
    }

    /// δ as `mount.set_rate_offset` poses it: canonical, and zero posed as the signature.
    pub fn signed_dec(v: f64) -> Option<Rate> {
        Rate::canonical(v).map(|r| if r == Rate::ZERO { Rate::SIGNATURE } else { r })
    }

    /// The value.
    pub fn value(self) -> f64 {
        f64::from_bits(self.0)
    }

    pub fn bits(self) -> u64 {
        self.0
    }

    /// The 16 lowercase hex digits of the `double`, byte 0 first.
    pub fn hex(self) -> String {
        hex(self.0)
    }
}

/// The 16 lowercase hex digits of a `double`'s bits, little-endian, byte 0 first (CT § 4.9).
pub fn hex(bits: u64) -> String {
    bits.to_le_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Whether δ read carries the signature: byte 0 at 0xff (CT §§ 4.10, 6.4).
pub fn signed(dec_bits: u64) -> bool {
    dec_bits & 0xff == 0xff
}

/// What byte 68 of `:GXAS#` reads after `:SXRr` posed `rho`: the board keeps 1 − ρ and gives back
/// 1 − (1 − ρ), fl(1 − fl(1 − ρ)) in `double` arithmetic (CT § 4.9, « Relecture »): the liaison
/// computes it itself, to the bit.
pub fn ra_readback(rho: Rate) -> u64 {
    (1.0 - (1.0 - rho.value())).to_bits()
}

/// A writing frame of the closed set (CT § 3), in its canonical form (CT § 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WriteFrame {
    /// `:SXRr,<hex16>#`: the rate offset in RA, ρ (CT § 4.9). Replies `1`, always.
    RateRa(Rate),
    /// `:SXRd,<hex16>#`: the rate offset in Dec, δ (CT § 4.10). Replies `1`, or `0` when the board
    /// does not compensate both axes, changing nothing.
    RateDec(Rate),
}

impl WriteFrame {
    /// The frame, as written on the line: 23 bytes.
    pub fn bytes(self) -> Vec<u8> {
        let (axis, rate) = match self {
            WriteFrame::RateRa(r) => ('r', r),
            WriteFrame::RateDec(r) => ('d', r),
        };
        format!(":SXR{axis},{}#", rate.hex()).into_bytes()
    }

    pub fn text(self) -> String {
        String::from_utf8_lossy(&self.bytes()).into_owned()
    }

    /// The one-character replies of its form (CT § 3): anything else is an invalid reply (D4).
    pub fn replies(self) -> &'static [u8] {
        match self {
            WriteFrame::RateRa(_) => b"1",
            WriteFrame::RateDec(_) => b"10",
        }
    }
}

/// Which delay a frame's reply has (D3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delay {
    /// `‹délai(c)›`.
    Command,
    /// `‹délai(:GXAS#)›`.
    Gxas,
}

impl Frame {
    /// Every frame of the type.
    pub const ALL: [Frame; 14] = [
        Frame::Gvp,
        Frame::Gvn,
        Frame::Gxas,
        Frame::Gtf,
        Frame::Ggf,
        Frame::Gxrg,
        Frame::Gxrt,
        Frame::Gxeo,
        Frame::Gxan,
        Frame::Gxar,
        Frame::Gxaf,
        Frame::Gvb,
        Frame::GvB,
        Frame::Gxcs,
    ];

    /// The frame, as written on the line.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Frame::Gvp => b":GVP#",
            Frame::Gvn => b":GVN#",
            Frame::Gxas => b":GXAS#",
            Frame::Gtf => b":Gtf#",
            Frame::Ggf => b":Ggf#",
            Frame::Gxrg => b":GXrg#",
            Frame::Gxrt => b":GXrt#",
            Frame::Gxeo => b":GXEO#",
            Frame::Gxan => b":GXAn#",
            Frame::Gxar => b":GXAr#",
            Frame::Gxaf => b":GXAf#",
            Frame::Gvb => b":GVb#",
            Frame::GvB => b":GVB#",
            Frame::Gxcs => b":GXCS#",
        }
    }

    /// The frame, as text, for the journal.
    pub fn text(self) -> &'static str {
        std::str::from_utf8(self.bytes()).unwrap_or("?")
    }

    /// The longest reply, `#` included (CT § 2.4: read up to `#`, or up to this plus one, beyond
    /// which the reply is invalid). `:GVP#` and `:GVN#` are given room for another product's name
    /// and version, which the liaison reads to say what the board announces (H1).
    pub fn max_reply(self) -> usize {
        match self {
            Frame::Gvp | Frame::Gvn => 32,
            Frame::Gxas => 137,
            Frame::Gtf => 10,
            Frame::Ggf => 11,
            Frame::Gxrg | Frame::Gxrt | Frame::Gxeo | Frame::Gxan => 2,
            Frame::Gxar => 15,
            Frame::Gxaf => 4,
            // CT § 3.3: 4 bytes, `240#`, `-1#`.
            Frame::Gvb | Frame::GvB => 4,
            // CT § 3.3: 121 bytes, 120 characters and `#`.
            Frame::Gxcs => 121,
        }
    }

    pub fn delay(self) -> Delay {
        match self {
            Frame::Gxas => Delay::Gxas,
            _ => Delay::Command,
        }
    }

    /// Checks the shape of a whole reply, `#` included (CT § 3, « Réponse » ; § 5.2 for
    /// `:GXAS#`, checked whole by [`crate::gxas::Gxas::parse`]; § 3.1 for `:GXCS#`, by
    /// [`crate::gxcs::Gxcs::parse`]).
    pub fn check(self, reply: &[u8]) -> Result<(), String> {
        let Some((&b'#', body)) = reply.split_last() else {
            return Err("no final #".into());
        };
        let ok = match self {
            Frame::Gvp | Frame::Gvn => body.iter().all(|b| (0x20..0x7f).contains(b) && *b != b'#'),
            Frame::Gxas => {
                return crate::gxas::Gxas::parse(reply)
                    .map(|_| ())
                    .map_err(|e| e.to_string());
            }
            Frame::Gtf => dms(body, 2),
            Frame::Ggf => dms(body, 3),
            Frame::Gxrg | Frame::Gxrt => body == b"y" || body == b"n",
            Frame::Gxeo => matches!(body, [b'0'..=b'7']),
            Frame::Gxan => matches!(body, [b'0'..=b'9']),
            Frame::Gxar => {
                !body.is_empty()
                    && body.len() <= 14
                    && body
                        .iter()
                        .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(b))
            }
            Frame::Gxaf => matches!(body, [b'C' | b'-', b'P' | b'-', b'I' | b'-']),
            Frame::Gvb => matches!(body, [b'-', b'1'] | [b'0'..=b'9']),
            Frame::GvB => matches!(body, [b'1'..=b'9', b'0'..=b'9', b'0'..=b'9']),
            Frame::Gxcs => {
                return crate::gxcs::Gxcs::parse(reply)
                    .map(|_| ())
                    .map_err(|e| e.to_string());
            }
        };
        if ok {
            Ok(())
        } else {
            Err(format!(
                "not the form of {}: {:?}",
                self.text(),
                String::from_utf8_lossy(reply)
            ))
        }
    }
}

/// `sD…D*MM:SS`, with `degrees` digits of degrees (CT § 4.2).
fn dms(body: &[u8], degrees: usize) -> bool {
    body.len() == degrees + 7
        && matches!(body[0], b'+' | b'-')
        && body[1..=degrees].iter().all(u8::is_ascii_digit)
        && body[degrees + 1] == b'*'
        && body[degrees + 2..degrees + 4]
            .iter()
            .all(u8::is_ascii_digit)
        && body[degrees + 4] == b':'
        && body[degrees + 5..].iter().all(u8::is_ascii_digit)
}

/// Reads an angle `sD…D*MM:SS` in degrees.
pub fn dms_degrees(text: &str) -> Option<f64> {
    let (sign, rest) = match text.as_bytes().first()? {
        b'+' => (1.0, &text[1..]),
        b'-' => (-1.0, &text[1..]),
        _ => return None,
    };
    let (d, rest) = rest.split_once('*')?;
    let (m, s) = rest.split_once(':')?;
    let d: f64 = d.parse().ok()?;
    let m: f64 = m.parse().ok()?;
    let s: f64 = s.parse().ok()?;
    Some(sign * (d + m / 60.0 + s / 3600.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_is_a_reading_of_the_closed_set_within_27_bytes() {
        // CT § 3: the readings, in their table's order.
        let closed = [
            ":GVP#", ":GVN#", ":GXAS#", ":Gtf#", ":Ggf#", ":GXrg#", ":GXrt#", ":GXEO#", ":GXAn#",
            ":GXAr#", ":GXAf#", ":GVb#", ":GVB#", ":GXCS#",
        ];
        // As many: `zip` alone would stop at the shorter, and a frame added to the type without
        // its line here would pass unseen.
        assert_eq!(Frame::ALL.len(), closed.len());
        for (frame, text) in Frame::ALL.iter().zip(closed) {
            assert_eq!(frame.text(), text);
            assert!(frame.bytes().len() <= 27);
            assert_eq!(frame.bytes()[0], b':');
            assert_eq!(frame.bytes().last(), Some(&b'#'));
        }
    }

    #[test]
    fn replies_are_checked_against_their_form() {
        assert!(Frame::Gvp.check(b"TeenAstro#").is_ok());
        assert!(Frame::Gvn.check(b"1.6.11#").is_ok());
        assert!(Frame::Gvn.check(b"1.6.11").is_err());
        // CT § 3, « Réponse »: a product or a version is printable text.
        assert!(Frame::Gvp.check(b"Teen\x01Astro#").is_err());
        assert!(Frame::Gvn.check(b"1.6.11\x7f#").is_err());
        assert!(Frame::Gtf.check(b"+45*00:00#").is_ok());
        assert!(Frame::Gtf.check(b"+45*00#").is_err());
        assert!(Frame::Ggf.check(b"-002*21:08#").is_ok());
        assert!(Frame::Ggf.check(b"+45*00:00#").is_err());
        // CT § 4.2: each digit of the minutes, the first included.
        assert!(Frame::Ggf.check(b"-002*x1:08#").is_err());
        assert!(Frame::Ggf.check(b"-002*2x:08#").is_err());
        assert!(Frame::Gtf.check(b"+45*x0:00#").is_err());
        assert!(Frame::Gxrg.check(b"n#").is_ok());
        assert!(Frame::Gxrt.check(b"x#").is_err());
        assert!(Frame::Gxeo.check(b"7#").is_ok());
        assert!(Frame::Gxeo.check(b"8#").is_err());
        assert!(Frame::Gxan.check(b"4#").is_ok());
        assert!(Frame::Gxar.check(b"12.345678#").is_ok());
        assert!(Frame::Gxar.check(b"#").is_err());
        assert!(Frame::Gxaf.check(b"-PI#").is_ok());
        assert!(Frame::Gxaf.check(b"XPI#").is_err());
        // CT § 3.1: the compilation's constants, and the configuration's packet.
        assert!(Frame::Gvb.check(b"3#").is_ok());
        assert!(Frame::Gvb.check(b"-1#").is_ok());
        assert!(Frame::Gvb.check(b"-#").is_err());
        assert!(Frame::Gvb.check(b"x#").is_err());
        assert!(Frame::GvB.check(b"240#").is_ok());
        assert!(Frame::GvB.check(b"24#").is_err());
        assert!(Frame::GvB.check(b"024#").is_err());
        let mut gxcs = b"A".repeat(120);
        gxcs.push(b'#');
        assert!(Frame::Gxcs.check(&gxcs).is_ok(), "90 zero bytes, XOR 0");
        assert!(Frame::Gxcs.check(b"8#").is_err());
        gxcs[0] = b'B';
        assert!(Frame::Gxcs.check(&gxcs).is_err(), "the checksum");
    }

    #[test]
    fn the_rate_frames_are_canonical_and_23_bytes() {
        // CT § 4.9: 16 hex digits, little-endian, byte 0 forced to 0xff when not zero.
        let one = Rate::canonical(1.0).unwrap();
        assert_eq!(one.hex(), "ff0000000000f03f");
        assert_eq!(one.value().to_bits(), 1.0f64.to_bits() | 0xff);
        assert!((one.value() - 1.0).abs() < 6e-14);
        assert_eq!(Rate::canonical(0.0), Some(Rate::ZERO));
        assert_eq!(Rate::canonical(-0.0), Some(Rate::ZERO));
        assert_eq!(Rate::canonical(f64::NAN), None);
        assert_eq!(Rate::canonical(f64::INFINITY), None);
        assert_eq!(
            WriteFrame::RateRa(Rate::ZERO).text(),
            ":SXRr,0000000000000000#"
        );
        // CT § 4.10: the signature, `:SXRd,ff00000000000000#`.
        assert_eq!(Rate::signed_dec(0.0), Some(Rate::SIGNATURE));
        assert_eq!(
            WriteFrame::RateDec(Rate::SIGNATURE).text(),
            ":SXRd,ff00000000000000#"
        );
        assert!(signed(Rate::SIGNATURE.bits()) && !signed(Rate::ZERO.bits()));
        for f in [
            WriteFrame::RateRa(Rate::canonical(-0.5).unwrap()),
            WriteFrame::RateDec(Rate::canonical(15.0).unwrap()),
        ] {
            assert_eq!(f.bytes().len(), 23);
            assert!(f.bytes().len() <= 27);
            assert!(f.bytes().iter().all(|b| b.is_ascii_graphic()));
        }
        // Every non-zero value posed has byte 0 at 0xff: a frame cut in its digits reads zero.
        for v in [1e-300, -3.25, 0.5, 14.999] {
            assert!(signed(Rate::canonical(v).unwrap().bits()));
            let text = WriteFrame::RateRa(Rate::canonical(v).unwrap()).text();
            assert!(text[6..].starts_with("ff"));
        }
    }

    #[test]
    fn rho_reads_back_as_the_board_computes_it() {
        // CT § 4.9: fl(1 − fl(1 − ρ)), exact for ρ in [1/2, 1] (Sterbenz).
        let r = Rate::canonical(0.75).unwrap();
        assert_eq!(ra_readback(r), r.bits());
        assert_eq!(ra_readback(Rate::ZERO), 0);
        let tiny = Rate::canonical(1e-17).unwrap();
        assert_eq!(
            f64::from_bits(ra_readback(tiny)),
            0.0,
            "|ρ| < 2^-54 reads 0"
        );
    }

    #[test]
    fn an_angle_reads_in_degrees() {
        assert_eq!(dms_degrees("+45*30:00"), Some(45.5));
        assert_eq!(dms_degrees("-002*00:36"), Some(-2.01));
        assert_eq!(dms_degrees("45*30:00"), None);
    }
}
