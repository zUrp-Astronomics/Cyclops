// SOURCE: cyclops — 4_Firmware/record/tests/common/mod.rs, what the record's tests share
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Scratch files, a seeded generator, records as owned values, and a forger that writes the
//! format's bytes by hand — from `README.md`'s table, not from the crate's encoder — so that the
//! files of other versions, and files the writer refuses to write, can be read.

#![allow(dead_code)] // Each test binary uses part of it.

use cyclops_record::{End, ReadError, Reader, Writer, crc32c};
use std::path::{Path, PathBuf};

/// A fresh, empty directory for one test.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("record")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// xorshift64*, seeded: the same bytes on every run.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| (self.next() >> 56) as u8).collect()
    }
}

/// A record to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rec {
    pub source: &'static str,
    pub kind: &'static str,
    pub time: u64,
    pub seq: u64,
    pub payload: Vec<u8>,
}

pub fn rec(source: &'static str, kind: &'static str, time: u64, seq: u64, payload: &[u8]) -> Rec {
    Rec {
        source,
        kind,
        time,
        seq,
        payload: payload.to_vec(),
    }
}

/// What a reader handed out, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Rec {
        source: String,
        kind: String,
        time: u64,
        seq: u64,
        payload: Vec<u8>,
    },
    BodyChecksum {
        file: usize,
        offset: u64,
        source: String,
        seq: u64,
    },
    Other(String),
}

impl From<&Rec> for Out {
    fn from(r: &Rec) -> Out {
        Out::Rec {
            source: r.source.into(),
            kind: r.kind.into(),
            time: r.time,
            seq: r.seq,
            payload: r.payload.clone(),
        }
    }
}

/// Writes `recs` to a new file `path`, in that order.
pub fn write(path: &Path, recs: &[Rec]) {
    let mut w = Writer::create(path).unwrap();
    for r in recs {
        w.append(r.source, r.kind, r.time, r.seq, &r.payload)
            .unwrap();
    }
    w.sync().unwrap();
}

/// Reads `paths` to the end.
pub fn read_all<P: AsRef<Path>>(paths: &[P]) -> (Vec<End>, Vec<Out>) {
    let mut reader = Reader::open(paths).unwrap();
    let mut out = Vec::new();
    while let Some(r) = reader.next() {
        out.push(owned(r));
    }
    (reader.ends().to_vec(), out)
}

pub fn owned(r: Result<cyclops_record::Record<'_>, ReadError>) -> Out {
    match r {
        Ok(r) => Out::Rec {
            source: r.source.as_str().into(),
            kind: r.kind.as_str().into(),
            time: r.time_ns,
            seq: r.seq,
            payload: r.payload.to_vec(),
        },
        Err(ReadError::BodyChecksum {
            file,
            offset,
            source,
            seq,
            ..
        }) => Out::BodyChecksum {
            file,
            offset,
            source: source.as_str().into(),
            seq,
        },
        Err(e) => Out::Other(e.to_string()),
    }
}

/// The offset at which each record of a file written from `recs` begins, and the file's length:
/// 16 bytes of file header, then 64 bytes of header and the payload for each.
pub fn offsets(recs: &[Rec]) -> (Vec<u64>, u64) {
    let mut at = 16u64;
    let mut v = Vec::new();
    for r in recs {
        v.push(at);
        at += 64 + r.payload.len() as u64;
    }
    (v, at)
}

/// A source or kind field: the name, padded with zeros to 16 bytes.
pub fn field(name: &[u8]) -> [u8; 16] {
    let mut f = [0u8; 16];
    f[..name.len()].copy_from_slice(name);
    f
}

/// A file header, by hand.
pub fn forge_file_header(major: u16, minor: u16) -> Vec<u8> {
    let mut h = b"CYRECORD".to_vec();
    h.extend_from_slice(&major.to_le_bytes());
    h.extend_from_slice(&minor.to_le_bytes());
    let crc = crc32c(&h);
    h.extend_from_slice(&crc.to_le_bytes());
    h
}

/// A record, by hand: its 64-byte header, then the extension and the payload.
pub fn forge_record(
    source: &[u8],
    kind: &[u8],
    time: u64,
    seq: u64,
    ext: &[u8],
    payload: &[u8],
) -> Vec<u8> {
    let mut body = ext.to_vec();
    body.extend_from_slice(payload);
    let mut h = Vec::with_capacity(64 + body.len());
    h.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    h.extend_from_slice(&(ext.len() as u32).to_le_bytes());
    h.extend_from_slice(&time.to_le_bytes());
    h.extend_from_slice(&seq.to_le_bytes());
    h.extend_from_slice(&field(source));
    h.extend_from_slice(&field(kind));
    h.extend_from_slice(&crc32c(&body).to_le_bytes());
    let crc = crc32c(&h);
    h.extend_from_slice(&crc.to_le_bytes());
    assert_eq!(h.len(), 64);
    h.extend_from_slice(&body);
    h
}
