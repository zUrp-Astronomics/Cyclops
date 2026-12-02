// SOURCE: cyclops — 4_Firmware/record/src/format.rs, the bytes of a record file
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The bytes of a record file, as `README.md` (« The format ») writes them. Every integer is
//! little-endian.
//!
//! ```text
//! file header, 16 bytes
//!   0  [u8; 8]  magic, "CYRECORD"
//!   8  u16      major version (1)
//!  10  u16      minor version (0)
//!  12  u32      CRC-32C of bytes 0..12
//! then records, one after the other, each a 64-byte header and its body
//!   0  u32      payload length, bytes (≤ MAX_PAYLOAD)
//!   4  u32      extension length, bytes (≤ MAX_EXT; 0 in 1.0)
//!   8  u64      date, ns of CLOCK_BOOTTIME
//!  16  u64      sequence number in its source
//!  24  [u8; 16] source, ASCII, padded with zeros
//!  40  [u8; 16] kind, ASCII, padded with zeros
//!  56  u32      CRC-32C of the body
//!  60  u32      CRC-32C of bytes 0..60 of this header
//!  64  body: the extension, then the payload
//! ```
//!
//! Public here: the four bounds a user of the crate names — [`FILE_HEADER_LEN`] and
//! [`RECORD_HEADER_LEN`] (the collector counts a file's bytes with them), [`MAX_PAYLOAD`] and
//! [`MAX_SOURCES`]. The rest (the magic, the versions, the longest name, the largest extension,
//! the header's encoder and decoder) is the crate's own: the format is `README.md`'s contract,
//! not an API.

use crate::crc::crc32c;
use crate::name::Name;

/// The first eight bytes of every record file.
pub(crate) const MAGIC: [u8; 8] = *b"CYRECORD";
/// The major version this crate writes and the only one it reads.
pub(crate) const MAJOR: u16 = 1;
/// The minor version this crate writes. It reads every minor of [`MAJOR`] (`README.md`,
/// « Versions »).
pub(crate) const MINOR: u16 = 0;
/// Length of the file header, bytes.
pub const FILE_HEADER_LEN: u64 = 16;
/// Length of a record's header, bytes.
pub const RECORD_HEADER_LEN: u64 = 64;
/// The longest source or kind, bytes.
pub(crate) const NAME_MAX: usize = 16;
/// The largest payload, bytes: 64 MiB, 2.6 times a raw full frame of the IMX477 (4056 × 3040 ×
/// 2 bytes), the largest sensor Cyclops drives. It bounds what a reader allocates for a record.
pub const MAX_PAYLOAD: u32 = 64 << 20;
/// The largest extension a later minor version may put in a record, bytes (64 KiB).
pub(crate) const MAX_EXT: u32 = 64 << 10;
/// The most sources one file holds. The writer and the reader keep the last date and number of
/// each in a table of this size; five are named today (camera, liaison, commands, measure,
/// pointing).
pub const MAX_SOURCES: usize = 16;

/// The file header of this crate's version.
pub(crate) fn file_header() -> [u8; FILE_HEADER_LEN as usize] {
    file_header_of(MAJOR, MINOR)
}

/// A file header of any version: the unit tests judge the headers of versions this crate does
/// not write.
fn file_header_of(major: u16, minor: u16) -> [u8; FILE_HEADER_LEN as usize] {
    let mut h = [0u8; FILE_HEADER_LEN as usize];
    h[0..8].copy_from_slice(&MAGIC);
    h[8..10].copy_from_slice(&major.to_le_bytes());
    h[10..12].copy_from_slice(&minor.to_le_bytes());
    let crc = crc32c(&h[0..12]);
    h[12..16].copy_from_slice(&crc.to_le_bytes());
    h
}

/// What the first bytes of a file say.
pub(crate) enum FileHead {
    /// A whole header, of major 1.
    Ok,
    /// Fewer than 16 bytes, which begin as a header does: a file cut before its header was whole.
    Torn,
    NotARecordFile,
    Checksum,
    UnknownMajor {
        major: u16,
        minor: u16,
    },
}

/// Judges the first `min(16, file length)` bytes of a file.
pub(crate) fn check_file_head(b: &[u8]) -> FileHead {
    let n = b.len().min(MAGIC.len());
    if b[..n] != MAGIC[..n] {
        return FileHead::NotARecordFile;
    }
    if b.len() < FILE_HEADER_LEN as usize {
        return FileHead::Torn;
    }
    if crc32c(&b[0..12]) != u32::from_le_bytes([b[12], b[13], b[14], b[15]]) {
        return FileHead::Checksum;
    }
    let major = u16::from_le_bytes([b[8], b[9]]);
    let minor = u16::from_le_bytes([b[10], b[11]]);
    if major != MAJOR {
        return FileHead::UnknownMajor { major, minor };
    }
    FileHead::Ok
}

/// A record's header, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) payload_len: u32,
    pub(crate) ext_len: u32,
    pub(crate) time_ns: u64,
    pub(crate) seq: u64,
    pub(crate) source: Name,
    pub(crate) kind: Name,
    pub(crate) body_crc: u32,
}

/// Why 64 bytes are not a record's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeadDefect {
    /// The header's own CRC does not match: an altered byte.
    Checksum,
    /// The CRC matches but a field breaks the format: a name, or a length above its bound. Only
    /// a writer other than this crate's produces it.
    Field,
}

impl Header {
    pub(crate) fn body_len(&self) -> u64 {
        u64::from(self.ext_len) + u64::from(self.payload_len)
    }

    pub(crate) fn encode(&self) -> [u8; RECORD_HEADER_LEN as usize] {
        let mut h = [0u8; RECORD_HEADER_LEN as usize];
        h[0..4].copy_from_slice(&self.payload_len.to_le_bytes());
        h[4..8].copy_from_slice(&self.ext_len.to_le_bytes());
        h[8..16].copy_from_slice(&self.time_ns.to_le_bytes());
        h[16..24].copy_from_slice(&self.seq.to_le_bytes());
        h[24..40].copy_from_slice(self.source.field());
        h[40..56].copy_from_slice(self.kind.field());
        h[56..60].copy_from_slice(&self.body_crc.to_le_bytes());
        let crc = crc32c(&h[0..60]);
        h[60..64].copy_from_slice(&crc.to_le_bytes());
        h
    }

    pub(crate) fn decode(h: &[u8; RECORD_HEADER_LEN as usize]) -> Result<Header, HeadDefect> {
        let u32_at = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
        let u64_at = |i: usize| {
            let mut b = [0u8; 8];
            b.copy_from_slice(&h[i..i + 8]);
            u64::from_le_bytes(b)
        };
        let name_at = |i: usize| {
            let mut b = [0u8; NAME_MAX];
            b.copy_from_slice(&h[i..i + NAME_MAX]);
            Name::from_field(&b)
        };
        if crc32c(&h[0..60]) != u32_at(60) {
            return Err(HeadDefect::Checksum);
        }
        let (payload_len, ext_len) = (u32_at(0), u32_at(4));
        if payload_len > MAX_PAYLOAD || ext_len > MAX_EXT {
            return Err(HeadDefect::Field);
        }
        let (Some(source), Some(kind)) = (name_at(24), name_at(40)) else {
            return Err(HeadDefect::Field);
        };
        Ok(Header {
            payload_len,
            ext_len,
            time_ns: u64_at(8),
            seq: u64_at(16),
            source,
            kind,
            body_crc: u32_at(56),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_decodes_to_what_was_encoded() {
        let h = Header {
            payload_len: 3,
            ext_len: 0,
            time_ns: 0x0102_0304_0506_0708,
            seq: u64::MAX,
            source: Name::new("camera").unwrap(),
            kind: Name::new("frame").unwrap(),
            body_crc: 0xDEAD_BEEF,
        };
        let b = h.encode();
        assert_eq!(&b[8..16], &[8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(&b[24..30], b"camera");
        assert_eq!(Header::decode(&b), Ok(h));
    }

    #[test]
    fn a_header_above_its_bounds_is_a_field_defect() {
        let mut h = Header {
            payload_len: MAX_PAYLOAD + 1,
            ext_len: 0,
            time_ns: 0,
            seq: 0,
            source: Name::new("s").unwrap(),
            kind: Name::new("k").unwrap(),
            body_crc: 0,
        };
        assert_eq!(Header::decode(&h.encode()), Err(HeadDefect::Field));
        h.payload_len = MAX_PAYLOAD;
        h.ext_len = MAX_EXT + 1;
        assert_eq!(Header::decode(&h.encode()), Err(HeadDefect::Field));
        h.ext_len = MAX_EXT;
        assert!(Header::decode(&h.encode()).is_ok());
    }

    #[test]
    fn the_file_header_is_judged_in_order() {
        let h = file_header();
        assert!(matches!(check_file_head(&h), FileHead::Ok));
        assert!(matches!(check_file_head(&h[..0]), FileHead::Torn));
        assert!(matches!(check_file_head(&h[..15]), FileHead::Torn));
        assert!(matches!(
            check_file_head(b"CYREX"),
            FileHead::NotARecordFile
        ));
        let mut bad = h;
        bad[11] ^= 1;
        assert!(matches!(check_file_head(&bad), FileHead::Checksum));
        assert!(matches!(
            check_file_head(&file_header_of(2, 0)),
            FileHead::UnknownMajor { major: 2, minor: 0 }
        ));
        assert!(matches!(
            check_file_head(&file_header_of(1, 9)),
            FileHead::Ok
        ));
    }
}
