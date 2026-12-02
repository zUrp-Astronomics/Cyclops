// SOURCE: cyclops — 4_Firmware/liaison/src/gxas.rs, the reading of :GXAS#
// AUTHOR: engineer
// DATE: 2026-10-17 (the domains' tops, tested: 2026-10-19, #252; the mount type's name: 2026-10-21,
// #201)
// STATUS: active

//! `:GXAS#`, the state of the mount in one packet (CT § 5): checked as the contract says (§ 5.2),
//! then decoded field by field (§ 5.3), the guiding state whole (étude E10 § 5.2, A6).

use std::fmt;

use cyclops_messages::liaison::{BoardUtc, GnssFlags, Guiding, MountStatus, mount_type_name};

/// A valid packet: its 102 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gxas {
    pub raw: [u8; 102],
}

/// Why a reply of `:GXAS#` is invalid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// Not 136 characters then `#`.
    Shape(usize),
    /// A character outside the base64 alphabet.
    Alphabet(u8),
    /// The XOR of bytes 0 to 100 is not byte 101.
    Checksum,
    /// A `double` that is not finite, or outside its field's domain (§ 5.2, the check of
    /// plausibility Cyclops adds).
    Implausible(&'static str),
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Invalid::Shape(n) => write!(f, ":GXAS# reply of {n} bytes, 137 expected"),
            Invalid::Alphabet(b) => write!(f, ":GXAS# reply with byte 0x{b:02x}"),
            Invalid::Checksum => write!(f, ":GXAS# checksum wrong"),
            Invalid::Implausible(field) => write!(f, ":GXAS# field {field} implausible"),
        }
    }
}

/// The `double` fields and their domains: CT § 5.3, and `Command_GX.cpp:170-191`, which computes
/// them (the right ascensions and the sidereal time in hours of [0, 24], the azimuth reduced to
/// [0, 360), the declinations and the altitude in [−90, 90]). The rates only have to be finite.
const DOUBLES: [(&str, usize, f64, f64); 9] = [
    ("ra", 12, 0.0, 24.0),
    ("dec", 20, -90.0, 90.0),
    ("alt", 28, -90.0, 90.0),
    ("az", 36, 0.0, 360.0),
    ("lst", 44, 0.0, 24.0),
    ("target_ra", 52, 0.0, 24.0),
    ("target_dec", 60, -90.0, 90.0),
    ("rate_ra", 68, f64::MIN, f64::MAX),
    ("rate_dec", 76, f64::MIN, f64::MAX),
];

/// Decodes `chars`, base64 without padding, four characters to three bytes, into `raw`
/// (`gxasB64Encode`, `Command_GX.cpp`): the alphabet of the packets of `:GXAS#` and `:GXCS#`. `Err`
/// names the first character outside the alphabet.
pub(crate) fn base64(chars: &[u8], raw: &mut [u8]) -> Result<(), u8> {
    debug_assert_eq!(chars.len() / 4 * 3, raw.len());
    for (group, chunk) in chars.chunks(4).enumerate() {
        let mut bits = 0u32;
        for &c in chunk {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return Err(c),
            };
            bits = bits << 6 | u32::from(v);
        }
        raw[group * 3..group * 3 + 3].copy_from_slice(&bits.to_be_bytes()[1..]);
    }
    Ok(())
}

impl Gxas {
    /// Checks a whole reply, in the contract's order (§ 5.2): 136 characters of the alphabet then
    /// `#`; 102 bytes; the XOR of bytes 0 to 100 equal to byte 101; then the `double`s finite and
    /// in their domain.
    pub fn parse(reply: &[u8]) -> Result<Gxas, Invalid> {
        if reply.len() != 137 || reply[136] != b'#' {
            return Err(Invalid::Shape(reply.len()));
        }
        let mut raw = [0u8; 102];
        base64(&reply[..136], &mut raw).map_err(Invalid::Alphabet)?;
        if raw[..101].iter().fold(0, |x, b| x ^ b) != raw[101] {
            return Err(Invalid::Checksum);
        }
        let gxas = Gxas { raw };
        for (name, offset, low, high) in DOUBLES {
            let v = gxas.f64_at(offset);
            if !v.is_finite() || v < low || v > high {
                return Err(Invalid::Implausible(name));
            }
        }
        Ok(gxas)
    }

    fn f64_at(&self, offset: usize) -> f64 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.raw[offset..offset + 8]);
        f64::from_le_bytes(b)
    }

    fn i32_at(&self, offset: usize) -> i32 {
        let mut b = [0u8; 4];
        b.copy_from_slice(&self.raw[offset..offset + 4]);
        i32::from_le_bytes(b)
    }

    fn bit(&self, byte: usize, bit: u8) -> bool {
        self.raw[byte] >> bit & 1 == 1
    }

    /// The packet, field by field (CT § 5.3).
    pub fn status(&self) -> MountStatus {
        let r = &self.raw;
        let guiding_state = r[3] >> 5;
        let mut focuser_position = [0u8; 4];
        focuser_position.copy_from_slice(&r[92..96]);
        MountStatus {
            tracking: self.bit(0, 0),
            slewing: self.bit(0, 1),
            tracking_mode: r[0] >> 2 & 3,
            park: r[0] >> 4 & 3,
            at_home: self.bit(0, 6),
            pier_beyond_pole: self.bit(0, 7),
            guide_rate: r[1] & 7,
            aligned: self.bit(1, 3),
            mount_type: r[1] >> 4 & 7,
            mount_type_name: mount_type_name(r[1] >> 4 & 7),
            spiral: self.bit(1, 7),
            guiding: Guiding {
                state: guiding_state,
                state_name: guiding_name(guiding_state),
                axis1: r[2] & 3,
                axis2: r[2] >> 2 & 3,
                pulse: self.bit(2, 7),
            },
            tracking_compensation: r[2] >> 4 & 3,
            motor_fault: self.bit(2, 6),
            gnss: GnssFlags {
                present: self.bit(3, 0),
                valid: self.bit(3, 1),
                time_synced: self.bit(3, 2),
                site_synced: self.bit(3, 3),
                hdop_small: self.bit(3, 4),
            },
            error: r[4],
            encoders: self.bit(5, 0),
            encoders_calibrating: self.bit(5, 1),
            push_to: self.bit(5, 2),
            motors: self.bit(5, 3),
            focuser: self.bit(5, 4),
            utc: BoardUtc {
                hour: r[6],
                minute: r[7],
                second: r[8],
                month: r[9],
                day: r[10],
                year2: r[11],
            },
            ra_hours: self.f64_at(12),
            dec_deg: self.f64_at(20),
            alt_deg: self.f64_at(28),
            az_deg: self.f64_at(36),
            lst_hours: self.f64_at(44),
            target_ra_hours: self.f64_at(52),
            target_dec_deg: self.f64_at(60),
            rate_ra: self.f64_at(68),
            rate_dec: self.f64_at(76),
            stored_rates: [self.i32_at(84), self.i32_at(88)],
            focuser_position: u32::from_le_bytes(focuser_position),
            focuser_speed: u16::from_le_bytes([r[96], r[97]]),
            utc_offset_tenths: i8::from_le_bytes([r[98]]),
            alignment_refs: r[99],
            alignment_phase: r[100] & 3,
            alignment_star: r[100] >> 2 & 7,
            goto_state: r[100] >> 5,
        }
    }
}

/// Byte 3 bits 5-7 of a move by hand, « buttons » (`GuidingRecenter`, `MountTypes.h:47`).
pub const GUIDING_BUTTONS: u8 = 3;

/// The name of a guiding state, byte 3 bits 5-7 (`MountTypes.h:47`).
fn guiding_name(state: u8) -> String {
    match state {
        0 => "none".into(),
        1 => "pulse".into(),
        2 => "st4".into(),
        3 => "buttons".into(),
        4 => "axis_rate".into(),
        n => format!("code_{n}"),
    }
}

/// Whether a state is the one of a board that has just restarted (degradation F4): at home or
/// parked, tracking stopped, the target at 0/0, no goto, no guiding, no spiral, no alignment
/// session visible.
pub fn reboot_state(s: &MountStatus) -> bool {
    (s.at_home || s.park == 2)
        && !s.tracking
        && !s.slewing
        && s.goto_state == 0
        && s.target_ra_hours == 0.0
        && s.target_dec_deg == 0.0
        && s.guiding.state == 0
        && !s.spiral
        && s.alignment_refs == 0
        && s.alignment_phase == 0
        && s.alignment_star == 0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    /// Encodes a packet as the board does: the checksum, base64, `#`.
    pub(crate) fn encode(mut raw: [u8; 102]) -> Vec<u8> {
        raw[101] = raw[..101].iter().fold(0, |x, b| x ^ b);
        let mut out = Vec::new();
        for chunk in raw.chunks(3) {
            let bits = u32::from(chunk[0]) << 16 | u32::from(chunk[1]) << 8 | u32::from(chunk[2]);
            for shift in [18, 12, 6, 0] {
                out.push(ALPHABET[(bits >> shift & 63) as usize]);
            }
        }
        out.push(b'#');
        out
    }

    pub(crate) fn packet() -> [u8; 102] {
        let mut raw = [0u8; 102];
        raw[0] = 0b0100_0000; // at home
        raw[1] = 0b0011_0000; // alt-az
        raw[2] = 0b1000_0110; // axis 1 backward, axis 2 forward, pulse
        raw[3] = 0b0010_0111; // pulse guiding; GNSS present, valid, time
        raw[5] = 0b0000_1000; // motors
        raw[6..12].copy_from_slice(&[21, 30, 15, 10, 14, 26]);
        raw[12..20].copy_from_slice(&12.5f64.to_le_bytes());
        raw[20..28].copy_from_slice(&(-30.25f64).to_le_bytes());
        raw[36..44].copy_from_slice(&359.5f64.to_le_bytes());
        raw[100] = 0b0010_0110; // goto equatorial, star 1, phase 2
        raw
    }

    #[test]
    fn a_packet_is_decoded_field_by_field() {
        let g = Gxas::parse(&encode(packet())).unwrap();
        let s = g.status();
        assert!(s.at_home && !s.tracking && s.motors && !s.push_to);
        assert_eq!(s.mount_type, 3);
        assert_eq!(s.mount_type_name, "alt_az");
        assert_eq!(
            s.guiding,
            Guiding {
                state: 1,
                state_name: "pulse".into(),
                axis1: 2,
                axis2: 1,
                pulse: true
            }
        );
        assert!(s.gnss.present && s.gnss.valid && s.gnss.time_synced && !s.gnss.site_synced);
        assert_eq!(
            (
                s.utc.hour,
                s.utc.minute,
                s.utc.second,
                s.utc.month,
                s.utc.day,
                s.utc.year2
            ),
            (21, 30, 15, 10, 14, 26)
        );
        assert_eq!((s.ra_hours, s.dec_deg, s.az_deg), (12.5, -30.25, 359.5));
        assert_eq!(
            (s.goto_state, s.alignment_star, s.alignment_phase),
            (1, 1, 2)
        );
    }

    #[test]
    fn a_reply_is_refused_on_shape_alphabet_checksum_and_domain() {
        let good = encode(packet());
        assert_eq!(Gxas::parse(&good[..136]), Err(Invalid::Shape(136)));
        let mut bad = good.clone();
        bad[5] = b'!';
        assert_eq!(Gxas::parse(&bad), Err(Invalid::Alphabet(b'!')));
        let mut bad = good.clone();
        bad[5] = if bad[5] == b'A' { b'B' } else { b'A' };
        assert_eq!(Gxas::parse(&bad), Err(Invalid::Checksum));
        let mut raw = packet();
        raw[20..28].copy_from_slice(&f64::NAN.to_le_bytes());
        assert_eq!(Gxas::parse(&encode(raw)), Err(Invalid::Implausible("dec")));
        let mut raw = packet();
        raw[44..52].copy_from_slice(&25.0f64.to_le_bytes());
        assert_eq!(Gxas::parse(&encode(raw)), Err(Invalid::Implausible("lst")));
    }

    /// CT § 5.2: the check of plausibility takes each domain closed at its top (`DOUBLES`) — a
    /// right ascension, a target's or the sidereal time of 24 h, a declination, a target's or an
    /// altitude of 90°, an azimuth of 360° are accepted; just beyond, refused.
    #[test]
    fn a_field_at_the_top_of_its_domain_is_plausible() {
        for (offset, top) in [
            (12, 24.0),
            (20, 90.0),
            (28, 90.0),
            (36, 360.0),
            (44, 24.0),
            (52, 24.0),
            (60, 90.0),
        ] {
            let mut raw = packet();
            raw[offset..offset + 8].copy_from_slice(&f64::to_le_bytes(top));
            assert!(Gxas::parse(&encode(raw)).is_ok(), "byte {offset} at {top}");
            raw[offset..offset + 8].copy_from_slice(&f64::to_le_bytes(top + 1e-9));
            assert!(
                Gxas::parse(&encode(raw)).is_err(),
                "byte {offset} past {top}"
            );
        }
    }

    #[test]
    fn the_reboot_state_is_the_one_of_f4() {
        let mut raw = packet();
        raw[2] = 0;
        raw[3] = 0;
        raw[12..28].fill(0);
        raw[100] = 0;
        let s = Gxas::parse(&encode(raw)).unwrap().status();
        assert!(reboot_state(&s));
        raw[0] |= 1; // tracking
        let s = Gxas::parse(&encode(raw)).unwrap().status();
        assert!(!reboot_state(&s));
    }
}
