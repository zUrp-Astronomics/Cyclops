// SOURCE: cyclops — 4_Firmware/fake-mount/tests/common/mod.rs, helpers of the fake mount's tests
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active
//
// What the tests share: a board configured as Cyclops expects it (alt-az, motors on), frames
// written the way the contract writes them, and a reader of `:GXAS#` written from the contract
// (`7_Docs/contrat-teenastro.md` §§ 5.2, 5.3), not from the firmware: it is what checks the
// firmware's packet.
#![allow(dead_code)]

use std::io::{self, Read, Write};
use std::time::Duration;

use cyclops_fake_mount::{Board, Config, Link, Port};

/// How long "another client" waits for silence after a frame.
pub const QUIET: Duration = Duration::from_millis(50);

/// Long enough for the board's setup (about 3.5 s) to end.
pub const BOOT: Duration = Duration::from_secs(4);

/// A board as a user would leave it for Cyclops: alt-az (`:S!3#`, which reboots it), at a site of
/// latitude +45° and longitude 0°, its clock at the configured instant. Configured through the
/// USB port, as the TeenAstro configuration tool would.
pub fn altaz_board() -> Board {
    altaz(Board::start(Config::default()).expect("power on"))
}

/// `board`, just powered on, configured as [`altaz_board`] does.
pub fn altaz(board: Board) -> Board {
    board.advance(BOOT).unwrap();
    let mut usb = board.link(Port::Usb);
    assert_eq!(
        usb.exchange(b":S!3#", QUIET).unwrap(),
        b"1",
        ":S!3# sets the mount type"
    );
    // The board reboots: one second, then its setup.
    board.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(board.reboots(), 1);
    assert_eq!(
        usb.exchange(b":St+45*00:00#", QUIET).unwrap(),
        b"1",
        "latitude"
    );
    assert_eq!(
        usb.exchange(b":Sg+000*00:00#", QUIET).unwrap(),
        b"1",
        "longitude"
    );
    board
}

/// Writes one frame and reads its reply, up to `#` included, or one character for the commands
/// that answer with one; `None` if nothing comes in `timeout`.
pub fn ask(link: &mut Link, frame: &[u8], one_char: bool, timeout: Duration) -> Option<Vec<u8>> {
    link.write_all(frame).unwrap();
    link.set_read_timeout(timeout);
    let mut reply = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match link.read(&mut byte) {
            Ok(_) => {
                reply.push(byte[0]);
                if one_char || byte[0] == b'#' {
                    return Some(reply);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {
                return if reply.is_empty() { None } else { Some(reply) };
            }
            Err(e) => panic!("{e}"),
        }
    }
}

/// `:SrL` in Cyclops's canonical form (contract § 4.5).
pub fn srl(ra_deg: f64) -> Vec<u8> {
    format!(":SrL{ra_deg:.9}#").into_bytes()
}

/// `:SdL` in Cyclops's canonical form (contract § 4.6).
pub fn sdl(dec_deg: f64) -> Vec<u8> {
    format!(":SdL{dec_deg:+.9}#").into_bytes()
}

/// Poses the target at hour angle `ha` (hours, east negative) and declination `dec` at the local
/// sidereal time `lst`, then syncs on it, as Cyclops does (contract § 6.2, steps 2 and 4). Returns
/// the reply of `:CM#`.
pub fn sync_at(shc: &mut Link, lst_hours: f64, ha_hours: f64, dec_deg: f64) -> Option<Vec<u8>> {
    let ra = ((lst_hours - ha_hours) * 15.0).rem_euclid(360.0);
    assert_eq!(
        ask(shc, &srl(ra), true, QUIET),
        Some(b"1".to_vec()),
        ":SrL accepted"
    );
    assert_eq!(
        ask(shc, &sdl(dec_deg), true, QUIET),
        Some(b"1".to_vec()),
        ":SdL accepted"
    );
    ask(shc, b":CM#", false, QUIET)
}

/// Reads `:GXAS#` every second until no goto is under way; panics after `limit`.
pub fn wait_goto_end(board: &Board, shc: &mut Link, limit: Duration) -> Gxas {
    let end = board.now() + limit;
    loop {
        let g = gxas(shc);
        if !g.slewing() {
            return g;
        }
        assert!(board.now() < end, "the goto did not end within {limit:?}");
        board.advance(Duration::from_secs(1)).unwrap();
    }
}

/// A `:GXAS#` packet, validated as the contract says (§ 5.2) and decoded (§ 5.3).
#[derive(Clone, Debug)]
pub struct Gxas {
    pub raw: [u8; 102],
}

#[derive(Debug, PartialEq, Eq)]
pub enum GxasError {
    Shape,
    Alphabet,
    Checksum,
}

impl Gxas {
    /// Checks a reply of `:GXAS#`: 136 characters of the base64 alphabet, then `#`; 102 bytes;
    /// the XOR of bytes 0 to 100 equal to byte 101.
    pub fn parse(reply: &[u8]) -> Result<Gxas, GxasError> {
        if reply.len() != 137 || reply[136] != b'#' {
            return Err(GxasError::Shape);
        }
        let mut raw = [0u8; 102];
        for (group, chunk) in reply[..136].chunks(4).enumerate() {
            let mut bits = 0u32;
            for &c in chunk {
                let v = match c {
                    b'A'..=b'Z' => c - b'A',
                    b'a'..=b'z' => c - b'a' + 26,
                    b'0'..=b'9' => c - b'0' + 52,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return Err(GxasError::Alphabet),
                };
                bits = bits << 6 | u32::from(v);
            }
            raw[group * 3..group * 3 + 3].copy_from_slice(&bits.to_be_bytes()[1..]);
        }
        if raw[..101].iter().fold(0, |x, b| x ^ b) != raw[101] {
            return Err(GxasError::Checksum);
        }
        Ok(Gxas { raw })
    }

    fn f64_at(&self, offset: usize) -> f64 {
        f64::from_le_bytes(self.raw[offset..offset + 8].try_into().unwrap())
    }

    pub fn tracking(&self) -> bool {
        self.raw[0] & 1 != 0
    }
    pub fn slewing(&self) -> bool {
        self.raw[0] & 2 != 0
    }
    pub fn tracking_mode(&self) -> u8 {
        self.raw[0] >> 2 & 3
    }
    pub fn park(&self) -> u8 {
        self.raw[0] >> 4 & 3
    }
    pub fn at_home(&self) -> bool {
        self.raw[0] & 0x40 != 0
    }
    pub fn pier_side(&self) -> bool {
        self.raw[0] & 0x80 != 0
    }
    pub fn aligned(&self) -> bool {
        self.raw[1] & 8 != 0
    }
    pub fn mount_type(&self) -> u8 {
        self.raw[1] >> 4 & 7
    }
    pub fn spiral(&self) -> bool {
        self.raw[1] & 0x80 != 0
    }
    /// Byte 3 bits 0-4: GNSS present, fix valid, time synchronised, place synchronised, HDOP small
    /// (contract § 5.3, H7).
    pub fn gnss_flags(&self) -> u8 {
        self.raw[3] & 0x1f
    }
    pub fn guiding_state(&self) -> u8 {
        self.raw[3] >> 5
    }
    pub fn error(&self) -> u8 {
        self.raw[4]
    }
    pub fn motors_on(&self) -> bool {
        self.raw[5] & 8 != 0
    }
    pub fn encoders_on(&self) -> bool {
        self.raw[5] & 1 != 0
    }
    pub fn focuser(&self) -> bool {
        self.raw[5] & 0x10 != 0
    }
    /// UTC hour, minute, second, month, day, year modulo 100.
    pub fn utc(&self) -> [u8; 6] {
        self.raw[6..12].try_into().unwrap()
    }
    pub fn ra_hours(&self) -> f64 {
        self.f64_at(12)
    }
    pub fn dec_deg(&self) -> f64 {
        self.f64_at(20)
    }
    pub fn alt_deg(&self) -> f64 {
        self.f64_at(28)
    }
    pub fn az_deg(&self) -> f64 {
        self.f64_at(36)
    }
    pub fn lst_hours(&self) -> f64 {
        self.f64_at(44)
    }
    pub fn target_ra_hours(&self) -> f64 {
        self.f64_at(52)
    }
    pub fn target_dec_deg(&self) -> f64 {
        self.f64_at(60)
    }
    pub fn rho(&self) -> f64 {
        self.f64_at(68)
    }
    pub fn delta(&self) -> f64 {
        self.f64_at(76)
    }
    pub fn align_refs(&self) -> u8 {
        self.raw[99]
    }
    pub fn align_phase(&self) -> u8 {
        self.raw[100] & 3
    }
    pub fn align_star(&self) -> u8 {
        self.raw[100] >> 2 & 7
    }
    pub fn goto_state(&self) -> u8 {
        self.raw[100] >> 5
    }
}

/// Reads `:GXAS#` on `link` and validates it.
pub fn gxas(link: &mut Link) -> Gxas {
    let reply = ask(link, b":GXAS#", false, Duration::from_millis(200)).expect(":GXAS# answers");
    Gxas::parse(&reply)
        .unwrap_or_else(|e| panic!(":GXAS# reply {:?}: {e:?}", String::from_utf8_lossy(&reply)))
}

/// The angle between two right ascensions, in arc seconds, wrapped.
pub fn ra_gap_arcsec(a_hours: f64, b_hours: f64) -> f64 {
    let d = (a_hours - b_hours) * 15.0;
    let d = (d + 540.0).rem_euclid(360.0) - 180.0;
    d.abs() * 3600.0
}
