//! `:GXCS#`, the configuration of the board in one packet (CT § 3.1): 120 base64 characters and
//! `#`, 90 bytes, byte 89 the XOR of bytes 0 to 88 (`Command_GX_AllConfig`,
//! `Command_GX.cpp:1008-1070`). The liaison reads it for the commissioning's microsteps and for
//! the configuration it publishes (`7_Docs/contrat-enregistrement.md` § 10, S1): **bytes 0 to 31
//! only, the two motors as they run**, which `gxcsPackAxis` packs from `ax.motor.*` in RAM
//! (`Command_GX.cpp:993-1006`). The bytes the firmware reads from the EEPROM (52-55, 60-67) are
//! not decoded: they may differ from what runs until the board restarts.

use std::fmt;

use cyclops_messages::liaison::{AxisConfiguration, BacklashSetting, Current};

/// A valid packet: its 90 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gxcs {
    pub raw: [u8; 90],
}

/// Why a reply of `:GXCS#` is not one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// Not 120 characters then `#`.
    Shape(usize),
    /// A character outside the base64 alphabet.
    Alphabet(u8),
    /// The XOR of bytes 0 to 88 is not byte 89.
    Checksum,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Invalid::Shape(n) => write!(f, ":GXCS# reply of {n} bytes, 121 expected"),
            Invalid::Alphabet(b) => write!(f, ":GXCS# reply with byte 0x{b:02x}"),
            Invalid::Checksum => write!(f, ":GXCS# checksum wrong"),
        }
    }
}

/// Where each motor starts in the packet: motor 1 is axis 1, motor 2 axis 2 (CT § 3.1).
const MOTORS: [usize; 2] = [0, 16];

impl Gxcs {
    /// Checks a whole reply: 120 characters of the alphabet then `#`; 90 bytes; the XOR of bytes
    /// 0 to 88 equal to byte 89 (CT § 3.1). Nothing else: the values are the board's.
    pub fn parse(reply: &[u8]) -> Result<Gxcs, Invalid> {
        if reply.len() != 121 || reply[120] != b'#' {
            return Err(Invalid::Shape(reply.len()));
        }
        let mut raw = [0u8; 90];
        crate::gxas::base64(&reply[..120], &mut raw).map_err(Invalid::Alphabet)?;
        if raw[..89].iter().fold(0, |x, b| x ^ b) != raw[89] {
            return Err(Invalid::Checksum);
        }
        Ok(Gxcs { raw })
    }

    fn u16_at(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.raw[offset], self.raw[offset + 1]])
    }

    fn u32_at(&self, offset: usize) -> u32 {
        let mut b = [0u8; 4];
        b.copy_from_slice(&self.raw[offset..offset + 4]);
        u32::from_le_bytes(b)
    }

    /// The motor that starts at `base` (`gxcsPackAxis`).
    fn axis(&self, base: usize) -> AxisConfiguration {
        let flags = self.raw[base + 15];
        AxisConfiguration {
            current: Current {
                low_ma: self.u16_at(base + 10),
                high_ma: self.u16_at(base + 12),
            },
            reduction: self.u32_at(base),
            steps_per_turn: self.u16_at(base + 4),
            microsteps: self.raw[base + 14],
            reversed: flags & 1 == 1,
            silent: flags >> 1 & 1 == 1,
            backlash_setting: BacklashSetting {
                arcsec: self.u16_at(base + 6),
                rate: self.u16_at(base + 8),
            },
        }
    }

    /// Axis 1, then axis 2.
    pub fn axes(&self) -> [AxisConfiguration; 2] {
        MOTORS.map(|base| self.axis(base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reply as the board encodes it: the checksum, base64, `#`.
    fn encode(mut raw: [u8; 90]) -> Vec<u8> {
        raw[89] = raw[..89].iter().fold(0, |x, b| x ^ b);
        encode_as_is(raw)
    }

    /// The 90 bytes in base64 and `#`, byte 89 as given.
    fn encode_as_is(raw: [u8; 90]) -> Vec<u8> {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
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

    /// Motor 1 and motor 2, each at its offset, little-endian, the flags bit by bit
    /// (`Command_GX.cpp:993-1006`); the bytes past 31 are not read.
    #[test]
    fn each_motor_is_decoded_at_its_offset_in_the_units_of_the_board() {
        let mut raw = [0u8; 90];
        raw[0..4].copy_from_slice(&1_800_000u32.to_le_bytes());
        raw[4..6].copy_from_slice(&200u16.to_le_bytes());
        raw[6..8].copy_from_slice(&300u16.to_le_bytes());
        raw[8..10].copy_from_slice(&32u16.to_le_bytes());
        raw[10..12].copy_from_slice(&500u16.to_le_bytes());
        raw[12..14].copy_from_slice(&1500u16.to_le_bytes());
        raw[14] = 4;
        raw[15] = 0b01;
        raw[16..20].copy_from_slice(&720_000u32.to_le_bytes());
        raw[20..22].copy_from_slice(&400u16.to_le_bytes());
        raw[22..24].copy_from_slice(&0u16.to_le_bytes());
        raw[24..26].copy_from_slice(&64u16.to_le_bytes());
        raw[26..28].copy_from_slice(&700u16.to_le_bytes());
        raw[28..30].copy_from_slice(&2000u16.to_le_bytes());
        raw[30] = 8;
        raw[31] = 0b10;
        raw[32..89].fill(0xa5);
        let reply = encode(raw);
        assert_eq!(reply.len(), 121);
        let [a1, a2] = Gxcs::parse(&reply).unwrap().axes();
        assert_eq!(
            a1,
            AxisConfiguration {
                current: Current {
                    low_ma: 500,
                    high_ma: 1500
                },
                reduction: 1_800_000,
                steps_per_turn: 200,
                microsteps: 4,
                reversed: true,
                silent: false,
                backlash_setting: BacklashSetting {
                    arcsec: 300,
                    rate: 32
                },
            }
        );
        assert_eq!(
            a2,
            AxisConfiguration {
                current: Current {
                    low_ma: 700,
                    high_ma: 2000
                },
                reduction: 720_000,
                steps_per_turn: 400,
                microsteps: 8,
                reversed: false,
                silent: true,
                backlash_setting: BacklashSetting {
                    arcsec: 0,
                    rate: 64
                },
            }
        );
    }

    /// CT § 3.1: 120 characters of the alphabet and `#`, byte 89 the XOR of bytes 0 to 88; any
    /// one of them broken, the reply is not one.
    #[test]
    fn a_reply_out_of_its_shape_or_its_checksum_is_refused() {
        let good = encode([7u8; 90]);
        assert!(Gxcs::parse(&good).is_ok());
        assert_eq!(Gxcs::parse(&good[..120]), Err(Invalid::Shape(120)));
        let mut long = good.clone();
        long.insert(0, b'A');
        assert_eq!(Gxcs::parse(&long), Err(Invalid::Shape(122)));
        let mut no_hash = good.clone();
        no_hash[120] = b'A';
        assert_eq!(Gxcs::parse(&no_hash), Err(Invalid::Shape(121)));
        let mut alphabet = good.clone();
        alphabet[5] = b'*';
        assert_eq!(Gxcs::parse(&alphabet), Err(Invalid::Alphabet(b'*')));
        // Byte 89 not the XOR of the others.
        let mut raw = [7u8; 90];
        raw[89] = raw[..89].iter().fold(0, |x, b| x ^ b) ^ 0x10;
        assert_eq!(Gxcs::parse(&encode_as_is(raw)), Err(Invalid::Checksum));
        raw[89] ^= 0x10;
        assert!(Gxcs::parse(&encode_as_is(raw)).is_ok());
    }
}
