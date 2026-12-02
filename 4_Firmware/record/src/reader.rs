// SOURCE: cyclops — 4_Firmware/record/src/reader.rs, the reader, the merge and the replay
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The reader: one or several files, their sources merged in time order, each record handed out
//! with its payload borrowed from the reader's buffer — and the replay, under a virtual clock.
//!
//! **How.** A file's records are in order for each of its sources, not across them (a frame dated
//! at its exposure is written after a state dated later). So [`Reader::open`] first walks each
//! file's headers, seeking over the bodies: it finds where the file stops being readable (its
//! [`End`]) and which sources it holds. Then one cursor per file and source walks that file again,
//! keeping only its source's records; the merge takes, among the cursors' next headers, the
//! smallest key. Each cursor holds one header, an 8 KiB read buffer and one payload buffer that
//! grows to its source's largest payload: memory depends on the number of cursors and the size of
//! the payloads, never on the size of the files.
//!
//! **The order.** The key is, in this order: the date; the source, as its bytes; the number; the
//! file's place in the list given to `open`. In one file a source's numbers strictly increase, so
//! two records share a key only if they are the same source and number in two files, and the
//! list's order decides. The order is total: the same files, in the same order, give the same
//! records in the same order.

use crate::crc::crc32c;
use crate::format::{
    FILE_HEADER_LEN, FileHead, HeadDefect, Header, MAX_SOURCES, RECORD_HEADER_LEN, check_file_head,
};
use crate::name::Name;
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Where a file stops being readable, found by [`Reader::open`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The file ends after a whole record (or after its header, when it holds none).
    Complete,
    /// The file ends inside the record — or the file header — that begins at `offset`: a cut
    /// during a write. Every record before it is read; the torn bytes are not.
    Torn { offset: u64 },
    /// The record header at `offset` is not one: its checksum fails, or it breaks the format.
    /// Every record before it is read; nothing from there on, since the length of the next
    /// record can no longer be trusted.
    Defect { offset: u64, defect: Defect },
}

/// What is wrong with the record header where a file stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Defect {
    /// Its CRC does not match: an altered byte.
    Checksum,
    /// Its CRC matches, but a field is outside the format (a name, a length above its bound).
    Field,
    /// Its date goes back for its source.
    TimeBackwards,
    /// Its number does not go forward for its source.
    SeqNotAfter,
    /// It brings a source beyond [`MAX_SOURCES`].
    TooManySources,
}

/// Why files could not be opened. `file` is the place of the file in the list given to `open`.
#[derive(Debug)]
pub enum OpenError {
    Io {
        file: usize,
        error: io::Error,
    },
    /// The file does not begin with the magic of a record file.
    NotARecordFile {
        file: usize,
    },
    /// The file header's CRC does not match.
    HeaderChecksum {
        file: usize,
    },
    /// A major version this crate does not read.
    UnknownMajor {
        file: usize,
        major: u16,
        minor: u16,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Io { file, error } => write!(f, "file {file}: {error}"),
            OpenError::NotARecordFile { file } => write!(f, "file {file}: not a record file"),
            OpenError::HeaderChecksum { file } => write!(f, "file {file}: header checksum fails"),
            OpenError::UnknownMajor { file, major, minor } => {
                write!(
                    f,
                    "file {file}: version {major}.{minor}, major {major} unknown"
                )
            }
        }
    }
}

impl std::error::Error for OpenError {}

/// A record that could not be handed out. The others still are.
#[derive(Debug)]
pub enum ReadError {
    /// The body of the record at `offset` does not match its CRC: an altered byte. Its header is
    /// sound, so it is reported at its place in the order, and the reading goes on.
    BodyChecksum {
        file: usize,
        offset: u64,
        source: Name,
        kind: Name,
        time_ns: u64,
        seq: u64,
    },
    /// Reading the file failed; this cursor (this file, this source) stops.
    Io {
        file: usize,
        source: Name,
        error: io::Error,
    },
    /// The header at `offset` is no longer the one `open` read: the file changed under the reader.
    /// This cursor stops.
    Changed {
        file: usize,
        offset: u64,
        source: Name,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::BodyChecksum {
                file,
                offset,
                source,
                seq,
                ..
            } => write!(
                f,
                "file {file}, offset {offset}: body checksum fails ({source}, number {seq})"
            ),
            ReadError::Io {
                file,
                source,
                error,
            } => write!(f, "file {file}, {source}: {error}"),
            ReadError::Changed {
                file,
                offset,
                source,
            } => {
                write!(
                    f,
                    "file {file}, offset {offset}, {source}: the file changed"
                )
            }
        }
    }
}

impl std::error::Error for ReadError {}

/// A record, its payload borrowed from the reader until the next call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    pub source: Name,
    pub kind: Name,
    /// ns of `CLOCK_BOOTTIME`.
    pub time_ns: u64,
    pub seq: u64,
    pub payload: &'a [u8],
}

/// Reads files, merged in time order.
#[derive(Debug)]
pub struct Reader {
    ends: Vec<End>,
    cursors: Vec<Cursor>,
    /// The cursor that handed out the last record, to move on at the next call.
    delivered: Option<usize>,
}

#[derive(Debug)]
struct Cursor {
    file: usize,
    source: Name,
    input: BufReader<File>,
    /// Offset of the next byte `input` reads.
    pos: u64,
    /// Where the readable part of the file ends, as `open` found it.
    end: u64,
    head: Head,
    /// Extension and payload of the last record handed out.
    body: Vec<u8>,
}

#[derive(Debug)]
enum Head {
    /// The next record of this cursor, and its offset; `input` is just after its header.
    Ready(Header, u64),
    Failed(ReadError),
    Done,
}

impl Reader {
    /// Opens `paths`, in that order (the order is the last key of the merge), and walks their
    /// headers. A file it cannot read at all is an error that names it; a file that stops being
    /// readable somewhere is read up to there, and [`Reader::ends`] says where and why.
    pub fn open<P: AsRef<Path>>(paths: &[P]) -> Result<Reader, OpenError> {
        let mut ends = Vec::with_capacity(paths.len());
        let mut cursors = Vec::new();
        for (file, path) in paths.iter().enumerate() {
            let path = path.as_ref();
            let io = |error| OpenError::Io { file, error };
            let mut input = BufReader::new(File::open(path).map_err(io)?);
            let len = input.get_ref().metadata().map_err(io)?.len();
            let (end, limit, sources) = scan(file, &mut input, len)?;
            ends.push(end);
            for source in sources {
                let mut input = BufReader::new(File::open(path).map_err(io)?);
                input.seek(SeekFrom::Start(FILE_HEADER_LEN)).map_err(io)?;
                let mut cursor = Cursor {
                    file,
                    source,
                    input,
                    pos: FILE_HEADER_LEN,
                    end: limit,
                    head: Head::Done,
                    body: Vec::new(),
                };
                cursor.advance();
                cursors.push(cursor);
            }
        }
        Ok(Reader {
            ends,
            cursors,
            delivered: None,
        })
    }

    /// Where each file stops being readable, in the order given to `open`.
    pub fn ends(&self) -> &[End] {
        &self.ends
    }

    /// The next record in time order, or `None` when every file is read.
    #[allow(clippy::should_implement_trait)] // A lending iterator: the payload borrows the reader.
    pub fn next(&mut self) -> Option<Result<Record<'_>, ReadError>> {
        self.next_until(u64::MAX)
    }

    /// The replay: the next record dated at or before `t_ns`, in time order, or `None` when
    /// there is none left up to `t_ns`. The record after it is kept for a later call with a
    /// later `t_ns`: asking for 0, 1, … t is asking for « everything dated up to t », in order.
    /// It reads no clock; the same files, asked the same `t_ns`, hand out the same records.
    pub fn next_until(&mut self, t_ns: u64) -> Option<Result<Record<'_>, ReadError>> {
        if let Some(i) = self.delivered.take() {
            self.cursors[i].advance();
        }
        let i = self.first()?;
        let cursor = &mut self.cursors[i];
        match std::mem::replace(&mut cursor.head, Head::Done) {
            Head::Done => None,
            Head::Failed(e) => Some(Err(e)),
            Head::Ready(h, offset) if h.time_ns > t_ns => {
                cursor.head = Head::Ready(h, offset);
                None
            }
            Head::Ready(h, offset) => match cursor.load(&h, offset) {
                Ok(()) => {
                    self.delivered = Some(i);
                    Some(Ok(Record {
                        source: h.source,
                        kind: h.kind,
                        time_ns: h.time_ns,
                        seq: h.seq,
                        payload: &cursor.body[h.ext_len as usize..],
                    }))
                }
                Err(e @ ReadError::BodyChecksum { .. }) => {
                    self.delivered = Some(i);
                    Some(Err(e))
                }
                Err(e) => Some(Err(e)),
            },
        }
    }

    /// The cursor whose head comes first: a failure at once, else the smallest key.
    fn first(&self) -> Option<usize> {
        let mut best: Option<(usize, (u64, Name, u64, usize))> = None;
        for (i, c) in self.cursors.iter().enumerate() {
            match &c.head {
                Head::Failed(_) => return Some(i),
                Head::Ready(h, _) => {
                    let key = (h.time_ns, h.source, h.seq, c.file);
                    if best.is_none_or(|(_, k)| key < k) {
                        best = Some((i, key));
                    }
                }
                Head::Done => {}
            }
        }
        best.map(|(i, _)| i)
    }
}

/// Walks a file's headers: where it stops being readable, the offset of that end, its sources.
fn scan(
    file: usize,
    input: &mut BufReader<File>,
    len: u64,
) -> Result<(End, u64, Vec<Name>), OpenError> {
    let io = |error| OpenError::Io { file, error };
    let mut head = [0u8; FILE_HEADER_LEN as usize];
    let n = len.min(FILE_HEADER_LEN) as usize;
    input.read_exact(&mut head[..n]).map_err(io)?;
    match check_file_head(&head[..n]) {
        FileHead::Ok => {}
        FileHead::Torn => return Ok((End::Torn { offset: 0 }, 0, Vec::new())),
        FileHead::NotARecordFile => return Err(OpenError::NotARecordFile { file }),
        FileHead::Checksum => return Err(OpenError::HeaderChecksum { file }),
        FileHead::UnknownMajor { major, minor } => {
            return Err(OpenError::UnknownMajor { file, major, minor });
        }
    }
    let mut last: Vec<(Name, u64, u64)> = Vec::with_capacity(MAX_SOURCES);
    let mut pos = FILE_HEADER_LEN;
    let end = loop {
        if pos == len {
            break End::Complete;
        }
        if len - pos < RECORD_HEADER_LEN {
            break End::Torn { offset: pos };
        }
        let mut b = [0u8; RECORD_HEADER_LEN as usize];
        input.read_exact(&mut b).map_err(io)?;
        let defect = |defect| End::Defect {
            offset: pos,
            defect,
        };
        let h = match Header::decode(&b) {
            Ok(h) => h,
            Err(HeadDefect::Checksum) => break defect(Defect::Checksum),
            Err(HeadDefect::Field) => break defect(Defect::Field),
        };
        let known = last.iter().position(|(s, _, _)| *s == h.source);
        match known {
            Some(i) if h.time_ns < last[i].1 => break defect(Defect::TimeBackwards),
            Some(i) if h.seq <= last[i].2 => break defect(Defect::SeqNotAfter),
            None if last.len() == MAX_SOURCES => break defect(Defect::TooManySources),
            _ => {}
        }
        if len - pos - RECORD_HEADER_LEN < h.body_len() {
            break End::Torn { offset: pos };
        }
        // Only a whole record makes its source known: a source whose first record is torn has
        // no cursor.
        match known {
            Some(i) => (last[i].1, last[i].2) = (h.time_ns, h.seq),
            None => last.push((h.source, h.time_ns, h.seq)),
        }
        input.seek_relative(h.body_len() as i64).map_err(io)?;
        pos += RECORD_HEADER_LEN + h.body_len();
    };
    Ok((end, pos, last.into_iter().map(|(s, _, _)| s).collect()))
}

impl Cursor {
    /// Moves to this cursor's next record, if there is one before the end.
    fn advance(&mut self) {
        self.head = match self.next_head() {
            Ok(Some((h, offset))) => Head::Ready(h, offset),
            Ok(None) => Head::Done,
            Err(e) => Head::Failed(e),
        };
    }

    fn next_head(&mut self) -> Result<Option<(Header, u64)>, ReadError> {
        let (file, source) = (self.file, self.source);
        let io = |error| ReadError::Io {
            file,
            source,
            error,
        };
        while self.pos < self.end {
            let offset = self.pos;
            let mut b = [0u8; RECORD_HEADER_LEN as usize];
            self.input.read_exact(&mut b).map_err(io)?;
            self.pos += RECORD_HEADER_LEN;
            let h = Header::decode(&b).map_err(|_| ReadError::Changed {
                file,
                offset,
                source,
            })?;
            if h.source == self.source {
                return Ok(Some((h, offset)));
            }
            self.input.seek_relative(h.body_len() as i64).map_err(io)?;
            self.pos += h.body_len();
        }
        Ok(None)
    }

    /// Reads the body of the record whose header was just read, and checks it.
    fn load(&mut self, h: &Header, offset: u64) -> Result<(), ReadError> {
        let n = h.body_len() as usize;
        self.body.clear();
        self.body.resize(n, 0);
        let read = self.input.read_exact(&mut self.body);
        if let Err(error) = read {
            return Err(ReadError::Io {
                file: self.file,
                source: self.source,
                error,
            });
        }
        self.pos += h.body_len();
        if crc32c(&self.body) != h.body_crc {
            return Err(ReadError::BodyChecksum {
                file: self.file,
                offset,
                source: h.source,
                kind: h.kind,
                time_ns: h.time_ns,
                seq: h.seq,
            });
        }
        Ok(())
    }
}
