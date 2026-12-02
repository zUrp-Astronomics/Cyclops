// SOURCE: cyclops — 4_Firmware/record/src/writer.rs, the writer of a record file
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The writer: it creates a file and appends records to it, nothing else.
//!
//! - **Never rewrites.** The file is created (`create_new`: an existing file is refused), written
//!   in sequence, never sought nor truncated. A writer does not reopen a file: after a restart,
//!   the session goes on in a new file, and the reader reads several — so a torn tail is always
//!   at the end of a file, never in its middle, by construction.
//! - **Refuses before writing.** A record whose date goes back, or whose number does not go
//!   forward, for its source, is refused with a typed error before any byte is written: the file
//!   is unchanged and the writer goes on.
//! - **Poisoned by an I/O error.** A write or an `fsync` that fails leaves the file in a state
//!   the writer no longer knows (part of a record, pages the kernel may have dropped): every
//!   later call is refused ([`AppendError::Poisoned`]). The caller opens a new file.
//! - **Durability, by [`Writer::sync`] only** (`README.md`, « Durability »). Each `append`
//!   hands its bytes to the kernel before it returns, with no buffer of its own: they survive the
//!   death of the process. They survive a power cut once `sync` has returned.
//! - **No allocation per record.** The header is built on the stack; the table of sources has a
//!   fixed size; the payload is written from the caller's slice.

use crate::crc::crc32c;
use crate::format::{Header, MAX_PAYLOAD, MAX_SOURCES, file_header};
use crate::name::{Name, NameError};
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Appends records to one file it created.
#[derive(Debug)]
pub struct Writer {
    file: File,
    sources: [Option<Last>; MAX_SOURCES],
    poisoned: bool,
}

/// The last date and number written for a source.
#[derive(Debug, Clone, Copy)]
struct Last {
    source: Name,
    time_ns: u64,
    seq: u64,
}

/// Why a record was not appended.
#[derive(Debug)]
pub enum AppendError {
    Source(NameError),
    Kind(NameError),
    PayloadTooLarge {
        len: usize,
    },
    /// A new source beyond [`MAX_SOURCES`].
    TooManySources,
    /// The date is before the last one written for this source.
    TimeBackwards {
        source: Name,
        last: u64,
        got: u64,
    },
    /// The number is not after the last one written for this source: numbers strictly increase,
    /// so that a source and a number name one record of a file.
    SeqNotAfter {
        source: Name,
        last: u64,
        got: u64,
    },
    /// A write or an `fsync` failed; the writer is poisoned from then on.
    Io(io::Error),
    /// An earlier I/O error poisoned the writer.
    Poisoned,
}

impl fmt::Display for AppendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppendError::Source(e) => write!(f, "source: {e}"),
            AppendError::Kind(e) => write!(f, "kind: {e}"),
            AppendError::PayloadTooLarge { len } => {
                write!(f, "payload of {len} bytes, {MAX_PAYLOAD} at most")
            }
            AppendError::TooManySources => write!(f, "more than {MAX_SOURCES} sources in one file"),
            AppendError::TimeBackwards { source, last, got } => {
                write!(f, "{source}: date {got} ns before the last one, {last} ns")
            }
            AppendError::SeqNotAfter { source, last, got } => {
                write!(f, "{source}: number {got} not after the last one, {last}")
            }
            AppendError::Io(e) => write!(f, "i/o: {e}"),
            AppendError::Poisoned => write!(f, "writer poisoned by an earlier i/o error"),
        }
    }
}

impl std::error::Error for AppendError {}

impl Writer {
    /// Creates the file `path`, which must not exist, writes its header and makes the file and
    /// its name durable (an `fsync` of the file, then of the directory that holds it — the one
    /// other thing the writer opens).
    pub fn create(path: impl AsRef<Path>) -> io::Result<Writer> {
        let path = path.as_ref();
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        file.write_all(&file_header())?;
        file.sync_all()?;
        let dir = match path.parent() {
            Some(d) if !d.as_os_str().is_empty() => d,
            _ => Path::new("."),
        };
        File::open(dir)?.sync_all()?;
        Ok(Writer {
            file,
            sources: [None; MAX_SOURCES],
            poisoned: false,
        })
    }

    /// Appends a record: `payload` from `source`, of kind `kind`, dated `time_ns` (ns of
    /// `CLOCK_BOOTTIME`), numbered `seq` in its source.
    ///
    /// For each source, dates do not go back (equal dates are allowed) and numbers strictly
    /// increase; the first record of a source may carry any date and number.
    pub fn append(
        &mut self,
        source: &str,
        kind: &str,
        time_ns: u64,
        seq: u64,
        payload: &[u8],
    ) -> Result<(), AppendError> {
        if self.poisoned {
            return Err(AppendError::Poisoned);
        }
        let source = Name::new(source).map_err(AppendError::Source)?;
        let kind = Name::new(kind).map_err(AppendError::Kind)?;
        let payload_len = u32::try_from(payload.len())
            .ok()
            .filter(|&n| n <= MAX_PAYLOAD)
            .ok_or(AppendError::PayloadTooLarge { len: payload.len() })?;
        let slot = self.slot(source)?;
        if let Some(last) = self.sources[slot] {
            if time_ns < last.time_ns {
                return Err(AppendError::TimeBackwards {
                    source,
                    last: last.time_ns,
                    got: time_ns,
                });
            }
            if seq <= last.seq {
                return Err(AppendError::SeqNotAfter {
                    source,
                    last: last.seq,
                    got: seq,
                });
            }
        }
        let header = Header {
            payload_len,
            ext_len: 0,
            time_ns,
            seq,
            source,
            kind,
            body_crc: crc32c(payload),
        };
        let written = self
            .file
            .write_all(&header.encode())
            .and_then(|()| self.file.write_all(payload));
        if let Err(e) = written {
            self.poisoned = true;
            return Err(AppendError::Io(e));
        }
        self.sources[slot] = Some(Last {
            source,
            time_ns,
            seq,
        });
        Ok(())
    }

    /// Makes every record appended so far durable (`fsync` of the file's data), and returns once
    /// it is. When to call it is the caller's choice (`README.md`, « Durability »).
    pub fn sync(&mut self) -> Result<(), AppendError> {
        if self.poisoned {
            return Err(AppendError::Poisoned);
        }
        self.file.sync_data().map_err(|e| {
            self.poisoned = true;
            AppendError::Io(e)
        })
    }

    /// The slot of `source` in the table: its own, or the first free one.
    fn slot(&self, source: Name) -> Result<usize, AppendError> {
        let mut free = None;
        for (i, s) in self.sources.iter().enumerate() {
            match s {
                Some(last) if last.source == source => return Ok(i),
                None if free.is_none() => free = Some(i),
                _ => {}
            }
        }
        free.ok_or(AppendError::TooManySources)
    }
}
