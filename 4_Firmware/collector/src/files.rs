// SOURCE: cyclops — 4_Firmware/collector/src/files.rs, the files of a session of the collector
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The files of a session: their names, when a new one is opened, the writer of the current one
//! (`cyclops_record::Writer`), the record each file starts with, and the free-space floor.
//!
//! - **A session** is one run of the collector: its files are `session-<run>-<file>.cyrec` in the
//!   directory it is given, `<run>` one more than the largest run already there (8 digits),
//!   `<file>` from 1 (6 digits). Sorted by name, a directory's files are in the order they were
//!   written, run after run; [`Reader::open`](cyclops_record::Reader::open) reads a session from
//!   its sorted list.
//! - **A file is never rewritten**: the writer creates it (`create_new`), and a name already there
//!   is an error, never a reason to write over it.
//! - **Each file starts with the boot's identity**: its first record is the collector's `boot`,
//!   the kernel's `boot_id` of the boot it is written in.
//! - **A new file is opened** before a record that would take the file past its size (a file
//!   with no record yet but its `boot` takes any record), when the collector asks (a new run of
//!   the liaison), and after an I/O error, which poisons the writer of the file it hit.
//! - **The floor**: no write takes the free space of the directory's filesystem below it. Before
//!   one would, the sink writes the collector's `floor` in its place, makes it durable, and
//!   stops; a run that starts below the floor creates no file.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use cyclops_record::format::RECORD_HEADER_LEN;
use cyclops_record::{AppendError, Writer};
use serde_json::json;

use crate::clock::boottime_ns;
use crate::collector::{BOOT, SOURCE_COLLECTOR, hole};

const PREFIX: &str = "session-";
const EXTENSION: &str = ".cyrec";
/// The file header of the format, before the first record.
const FILE_HEADER_LEN: u64 = cyclops_record::format::FILE_HEADER_LEN;
/// The payload of a `floor` record at most: six fields, numbers and names of 16 bytes at most.
pub const FLOOR_PAYLOAD_MAX: u64 = 512;
/// The room a `floor` record takes in a file at most: every write leaves it free above the floor.
const FLOOR_RECORD_MAX: u64 = RECORD_HEADER_LEN + FLOOR_PAYLOAD_MAX;
/// The longest `boot_id` taken: the kernel's is 36 characters.
const BOOT_ID_MAX: usize = 64;

/// The name of the file `file` of the run `run`.
pub fn file_name(run: u64, file: u64) -> String {
    format!("{PREFIX}{run:08}-{file:06}{EXTENSION}")
}

/// The run and the file a name of [`file_name`]'s schema says; `None` for any other name.
pub fn parse_name(name: &str) -> Option<(u64, u64)> {
    let middle = name.strip_prefix(PREFIX)?.strip_suffix(EXTENSION)?;
    let (run, file) = middle.split_once('-')?;
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u64>().ok())
            .flatten()
    };
    Some((number(run)?, number(file)?))
}

/// The collector cannot go on: it says why on its standard error and exits with a non-zero
/// status — 3 when it stopped at the free-space floor or started below it, 1 otherwise.
#[derive(Debug, PartialEq, Eq)]
pub struct Fatal {
    pub why: String,
    /// It stopped at the free-space floor, or started below it.
    pub at_floor: bool,
}

impl Fatal {
    pub fn new(why: impl Into<String>) -> Fatal {
        Fatal {
            why: why.into(),
            at_floor: false,
        }
    }

    pub fn floor(why: impl Into<String>) -> Fatal {
        Fatal {
            why: why.into(),
            at_floor: true,
        }
    }
}

impl fmt::Display for Fatal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Fatal {}

/// The free space of a filesystem, as the collector counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Free {
    /// The bytes a writer without privilege can still take: the blocks reserved to root are not
    /// counted.
    pub bytes: u64,
    /// The filesystem's block, the unit it gives space in.
    pub block: u64,
}

/// Where the collector reads the free space of its directory's filesystem.
pub trait Space: Send {
    fn free(&mut self) -> io::Result<Free>;
}

/// The filesystem's own count: `fstatvfs` on the directory, `f_bavail` blocks of `f_frsize`
/// bytes — the space a writer without privilege can take. The directory is held open, so its
/// filesystem is read even after its name is gone.
#[derive(Debug)]
pub struct Statvfs {
    dir: File,
}

impl Statvfs {
    pub fn open(dir: &Path) -> io::Result<Statvfs> {
        Ok(Statvfs {
            dir: File::open(dir)?,
        })
    }
}

impl Space for Statvfs {
    fn free(&mut self) -> io::Result<Free> {
        let s = rustix::fs::fstatvfs(&self.dir)?;
        let block = if s.f_frsize > 0 {
            s.f_frsize
        } else {
            s.f_bsize
        };
        Ok(Free {
            bytes: s.f_bavail.saturating_mul(block),
            block: block.max(1),
        })
    }
}

/// What a write takes of the free space at most: its bytes rounded up to the block, and one block
/// more — the block a write across a block's end starts, or one of the filesystem's own (an inode,
/// a directory's entry, an extent).
pub fn cost(bytes: u64, block: u64) -> u64 {
    let block = block.max(1);
    bytes
        .div_ceil(block)
        .saturating_mul(block)
        .saturating_add(block)
}

/// Why a record was not written.
#[derive(Debug)]
pub enum Failure {
    /// The writer refused it (its date or its number, for its source): the file is unchanged.
    Refused(AppendError),
    /// An I/O error hit the file `lost`; the sink now writes a new file, and the record is not
    /// written yet.
    Io(IoLoss),
    /// No new file could be opened, or the floor is reached: the sink stopped.
    Fatal(Fatal),
}

/// A file an I/O error poisoned: what may be lost of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoLoss {
    /// Its name, in the directory.
    pub file: String,
    pub error: String,
    /// The records appended to it, its `boot` included.
    pub records: u64,
    /// Of them, those the last `sync` that returned made durable: a power cut may lose the
    /// others; a torn last record is not read.
    pub synced: u64,
}

/// A record to write: a line of a source, with its own date and number, or one of the
/// collector's, dated and numbered by the sink when it writes it.
#[derive(Clone, Copy, Debug)]
pub enum Entry<'a> {
    Line {
        source: &'a str,
        kind: &'a str,
        time_ns: u64,
        seq: u64,
        payload: &'a [u8],
    },
    /// A record of the source `collector`: dated when it is written, numbered by the collector's
    /// count — the sink's, since it writes the `boot` and the `floor` of that source itself, and a
    /// `boot` may come between a hole and its record when a new file opens.
    Own { kind: &'a str, payload: &'a [u8] },
}

impl<'a> Entry<'a> {
    fn len(&self) -> u64 {
        let payload = match self {
            Entry::Line { payload, .. } | Entry::Own { payload, .. } => payload.len(),
        };
        RECORD_HEADER_LEN + payload as u64
    }

    fn names(&self) -> (&'a str, &'a str) {
        match *self {
            Entry::Line { source, kind, .. } => (source, kind),
            Entry::Own { kind, .. } => (SOURCE_COLLECTOR, kind),
        }
    }
}

/// What a sink is given.
pub struct Options {
    /// A new file before a record would take the current one past this size.
    pub max_bytes: u64,
    /// The kernel's `boot_id` of this boot, written first in each file.
    pub boot_id: String,
    /// The free space no write takes the filesystem below, in bytes.
    pub floor: u64,
    pub space: Box<dyn Space>,
}

/// The current file of a session and its writer.
pub struct Sink {
    dir: PathBuf,
    run: u64,
    file: u64,
    path: PathBuf,
    writer: Writer,
    max_bytes: u64,
    /// The file's size, in bytes.
    bytes: u64,
    /// The records appended to it, its `boot` included.
    records: u64,
    synced: u64,
    /// The payload of the `boot` each file starts with.
    boot: Vec<u8>,
    /// The collector's count: the last number of its source.
    own_seq: u64,
    floor: u64,
    space: Box<dyn Space>,
}

/// The free space read, against what writes need.
struct Room {
    free: Free,
    /// What the writes take at most, the room of a `floor` after them included.
    needed: u64,
}

impl Room {
    fn fits(&self, floor: u64) -> bool {
        self.free.bytes >= floor.saturating_add(self.needed)
    }
}

impl Sink {
    /// Opens the first file of a new run in `dir`, which must exist, if the free space allows a
    /// file — its header, its `boot` and the room of a `floor`, above the floor. Below it, no file
    /// is created.
    pub fn open(dir: &Path, options: Options) -> Result<Sink, Fatal> {
        let Options {
            max_bytes,
            boot_id,
            floor,
            mut space,
        } = options;
        let boot = json!({ "boot_id": boot_id }).to_string().into_bytes();
        let run = next_run(dir)
            .map_err(|e| Fatal::new(format!("cannot read the directory {}: {e}", dir.display())))?;
        let room = room(space.as_mut(), dir, &new_file_writes(&boot, None))?;
        if !room.fits(floor) {
            return Err(Fatal::floor(format!(
                "below the free-space floor at start: {} bytes free on the filesystem of {}, \
                 the floor {floor} bytes and a new file {} bytes: no file opened",
                room.free.bytes,
                dir.display(),
                room.needed
            )));
        }
        let (path, writer) = create(dir, run, 1)?;
        let mut sink = Sink {
            dir: dir.to_path_buf(),
            run,
            file: 1,
            path,
            writer,
            max_bytes,
            bytes: FILE_HEADER_LEN,
            records: 0,
            synced: 0,
            boot,
            own_seq: 0,
            floor,
            space,
        };
        sink.write_boot()?;
        Ok(sink)
    }

    /// The current file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Records appended to the current file, its `boot` included.
    pub fn records(&self) -> u64 {
        self.records
    }

    /// Appends a record to the current file, after opening a new one if it would take the file
    /// past its size — or, if the free space would go below the floor, writes the `floor` instead
    /// and stops.
    pub fn put(&mut self, entry: Entry<'_>) -> Result<(), Failure> {
        let len = entry.len();
        let rotate = self.records > 1 && self.bytes + len > self.max_bytes;
        let writes = if rotate {
            new_file_writes(&self.boot, Some(len))
        } else {
            vec![len]
        };
        let room = self.room(&writes).map_err(Failure::Fatal)?;
        if !room.fits(self.floor) {
            return Err(Failure::Fatal(self.stop(Some(entry), &room)));
        }
        if rotate {
            self.close_and_open()?;
        }
        self.write(entry)
    }

    /// Makes the records appended so far durable, if there are new ones.
    pub fn sync(&mut self) -> Result<(), Failure> {
        if self.synced == self.records {
            return Ok(());
        }
        match self.writer.sync() {
            Ok(()) => {
                self.synced = self.records;
                Ok(())
            }
            Err(e) => Err(self.poisoned(&e)),
        }
    }

    /// Closes the current file, made durable, for a new one — or, if the free space would go
    /// below the floor, writes the `floor` in it and stops. An error of the last `sync` is an
    /// [`IoLoss`]: the new file is opened all the same.
    pub fn next_file(&mut self) -> Result<(), Failure> {
        let room = self
            .room(&new_file_writes(&self.boot, None))
            .map_err(Failure::Fatal)?;
        if !room.fits(self.floor) {
            return Err(Failure::Fatal(self.stop(None, &room)));
        }
        self.close_and_open()
    }

    fn close_and_open(&mut self) -> Result<(), Failure> {
        let synced = self.sync();
        if let Err(Failure::Io(_) | Failure::Fatal(_)) = synced {
            return synced;
        }
        self.open_next().map_err(Failure::Fatal)
    }

    fn room(&mut self, writes: &[u64]) -> Result<Room, Fatal> {
        room(self.space.as_mut(), &self.dir, writes)
    }

    /// Writes a record to the current file, as it is.
    fn write(&mut self, entry: Entry<'_>) -> Result<(), Failure> {
        let len = entry.len();
        let written = match entry {
            Entry::Line {
                source,
                kind,
                time_ns,
                seq,
                payload,
            } => self.writer.append(source, kind, time_ns, seq, payload),
            Entry::Own { kind, payload } => {
                let seq = self.own_seq + 1;
                let written =
                    self.writer
                        .append(SOURCE_COLLECTOR, kind, boottime_ns(), seq, payload);
                if written.is_ok() {
                    self.own_seq = seq;
                }
                written
            }
        };
        match written {
            Ok(()) => {
                self.bytes += len;
                self.records += 1;
                Ok(())
            }
            Err(e @ (AppendError::Io(_) | AppendError::Poisoned)) => Err(self.poisoned(&e)),
            Err(e) => Err(Failure::Refused(e)),
        }
    }

    /// The floor is reached: the `floor` in the current file, in place of `next`, made durable;
    /// and what the collector says as it stops.
    fn stop(&mut self, next: Option<Entry<'_>>, room: &Room) -> Fatal {
        let (source, kind, bytes) = match next {
            Some(entry) => {
                let (source, kind) = entry.names();
                (Some(source), Some(kind), Some(entry.len()))
            }
            None => (None, None, None),
        };
        let body = json!({
            "floor_bytes": self.floor,
            "free_bytes": room.free.bytes,
            "needed_bytes": room.needed,
            "source": source,
            "kind": kind,
            "bytes": bytes,
        });
        let payload = body.to_string().into_bytes();
        let file = self.file_name();
        let recorded = self
            .write(Entry::Own {
                kind: hole::FLOOR,
                payload: &payload,
            })
            .and_then(|()| self.sync());
        let said = match recorded {
            Ok(()) => format!("{} written in {file}, made durable", hole::FLOOR),
            Err(Failure::Io(loss)) => format!(
                "the {} not recorded: an i/o error on {}: {}",
                hole::FLOOR,
                loss.file,
                loss.error
            ),
            Err(Failure::Refused(e)) => format!("the {} refused by the writer: {e}", hole::FLOOR),
            Err(Failure::Fatal(fatal)) => format!("the {} not recorded: {fatal}", hole::FLOOR),
        };
        Fatal::floor(format!(
            "stopped at the free-space floor: {body}; {said}; nothing more is written, nothing \
             is deleted"
        ))
    }

    /// The writer is poisoned: a new file, and what may be lost of the old one.
    fn poisoned(&mut self, error: &AppendError) -> Failure {
        let loss = IoLoss {
            file: self.file_name(),
            error: error.to_string(),
            records: self.records,
            synced: self.synced,
        };
        let room = match self.room(&new_file_writes(&self.boot, None)) {
            Ok(room) => room,
            Err(fatal) => return Failure::Fatal(fatal),
        };
        if !room.fits(self.floor) {
            // The poisoned file cannot take the `floor`: the stop is said on standard error only.
            return Failure::Fatal(Fatal::floor(format!(
                "an i/o error on {}: {}; then the free-space floor: {} bytes free, the floor {} \
                 bytes and a new file {} bytes — no new file opened, the {} not recorded",
                loss.file,
                loss.error,
                room.free.bytes,
                self.floor,
                room.needed,
                hole::FLOOR
            )));
        }
        match self.open_next() {
            Ok(()) => Failure::Io(loss),
            Err(Fatal { why, at_floor }) => Failure::Fatal(Fatal {
                why: format!("an i/o error on {}: {}; {why}", loss.file, loss.error),
                at_floor,
            }),
        }
    }

    fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The next file of the run, and its `boot`.
    fn open_next(&mut self) -> Result<(), Fatal> {
        let (path, writer) = create(&self.dir, self.run, self.file + 1)?;
        self.file += 1;
        self.path = path;
        self.writer = writer;
        self.bytes = FILE_HEADER_LEN;
        self.records = 0;
        self.synced = 0;
        self.write_boot()
    }

    /// The first record of a file: the boot's identity.
    fn write_boot(&mut self) -> Result<(), Fatal> {
        let boot = std::mem::take(&mut self.boot);
        let written = self.write(Entry::Own {
            kind: BOOT,
            payload: &boot,
        });
        self.boot = boot;
        match written {
            Ok(()) => Ok(()),
            Err(Failure::Fatal(fatal)) => Err(fatal),
            Err(Failure::Refused(e)) => Err(Fatal::new(format!(
                "the {BOOT} of {} refused: {e}",
                self.path.display()
            ))),
            Err(Failure::Io(loss)) => Err(Fatal::new(format!(
                "i/o errors on two files in a row: {} ({}), at its first record",
                loss.file, loss.error
            ))),
        }
    }
}

/// The writes of a new file: its header, its `boot`, and the record that asks for it.
fn new_file_writes(boot: &[u8], record: Option<u64>) -> Vec<u64> {
    let mut writes = vec![FILE_HEADER_LEN, RECORD_HEADER_LEN + boot.len() as u64];
    writes.extend(record);
    writes
}

/// The free space of `dir`'s filesystem now, and what `writes` and a `floor` after them take of
/// it at most.
fn room(space: &mut dyn Space, dir: &Path, writes: &[u64]) -> Result<Room, Fatal> {
    let free = space.free().map_err(|e| {
        Fatal::new(format!(
            "cannot read the free space of the filesystem of {}: {e}",
            dir.display()
        ))
    })?;
    let needed = writes
        .iter()
        .chain([&FLOOR_RECORD_MAX])
        .fold(0u64, |sum, &w| sum.saturating_add(cost(w, free.block)));
    Ok(Room { free, needed })
}

/// The kernel's `boot_id` of this boot, read from `path` (`/proc/sys/kernel/random/boot_id`):
/// printable ASCII without space, 1 to 64 bytes, its end of line dropped.
pub fn read_boot_id(path: &Path) -> Result<String, Fatal> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        Fatal::new(format!(
            "cannot read the boot's identity {}: {e}",
            path.display()
        ))
    })?;
    let id = text.trim_end_matches(['\n', '\r']);
    if id.is_empty() || id.len() > BOOT_ID_MAX || !id.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Fatal::new(format!(
            "the boot's identity {} is not 1 to {BOOT_ID_MAX} printable characters: {id:?}",
            path.display()
        )));
    }
    Ok(id.to_string())
}

/// One more than the largest run in `dir`.
fn next_run(dir: &Path) -> io::Result<u64> {
    let mut last = 0;
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        if let Some((run, _)) = name.to_str().and_then(parse_name) {
            last = last.max(run);
        }
    }
    Ok(last + 1)
}

fn create(dir: &Path, run: u64, file: u64) -> Result<(PathBuf, Writer), Fatal> {
    let path = dir.join(file_name(run, file));
    match Writer::create(&path) {
        Ok(writer) => Ok((path, writer)),
        Err(e) => Err(Fatal::new(format!(
            "cannot open a new file {}: {e}",
            path.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_its_run_and_its_file_and_sorts_in_their_order() {
        assert_eq!(file_name(42, 3), "session-00000042-000003.cyrec");
        assert_eq!(parse_name("session-00000042-000003.cyrec"), Some((42, 3)));
        for other in [
            "session-00000042.cyrec",
            "session--000003.cyrec",
            "session-0000004x-000003.cyrec",
            "session-00000042-000003.cyrec.tmp",
            "notes.txt",
        ] {
            assert_eq!(parse_name(other), None, "{other}");
        }
        let mut names = vec![file_name(2, 1), file_name(1, 10), file_name(1, 2)];
        names.sort();
        assert_eq!(names, [file_name(1, 2), file_name(1, 10), file_name(2, 1)]);
    }

    /// A write is counted in whole blocks, and one more.
    #[test]
    fn a_write_costs_its_blocks_and_one_more() {
        assert_eq!(cost(0, 4096), 4096);
        assert_eq!(cost(1, 4096), 8192);
        assert_eq!(cost(4096, 4096), 8192);
        assert_eq!(cost(4097, 4096), 12288);
        assert_eq!(cost(10, 0), 11, "a block of 0 is taken as 1");
        assert_eq!(cost(u64::MAX, 4096), u64::MAX, "no overflow");
    }

    /// The largest `floor` the sink can write fits the room every write leaves for it.
    #[test]
    fn the_largest_floor_fits_its_room() {
        let name = "a".repeat(16);
        let body = json!({
            "floor_bytes": u64::MAX,
            "free_bytes": u64::MAX,
            "needed_bytes": u64::MAX,
            "source": name,
            "kind": name,
            "bytes": u64::MAX,
        });
        assert!(body.to_string().len() as u64 <= FLOOR_PAYLOAD_MAX);
    }

    /// The real filesystem's count: whole blocks of a sensible size.
    #[test]
    fn statvfs_reads_the_free_space_of_a_directory() {
        let free = Statvfs::open(&std::env::temp_dir())
            .unwrap()
            .free()
            .unwrap();
        assert!(free.block.is_power_of_two(), "{free:?}");
        assert!(free.bytes.is_multiple_of(free.block), "{free:?}");
    }

    #[test]
    fn a_boot_id_is_read_as_the_kernel_writes_it_and_refused_otherwise() {
        let dir = std::env::temp_dir().join(format!("cyclops-boot-id-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("boot_id");
        std::fs::write(&path, "0f3a5c1e-2b4d-4e6f-8a9b-0c1d2e3f4a5b\n").unwrap();
        assert_eq!(
            read_boot_id(&path).unwrap(),
            "0f3a5c1e-2b4d-4e6f-8a9b-0c1d2e3f4a5b"
        );
        for bad in ["", "\n", "two words\n", &"x".repeat(65)] {
            std::fs::write(&path, bad).unwrap();
            assert!(read_boot_id(&path).is_err(), "{bad:?}");
        }
        assert!(read_boot_id(&dir.join("absent")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        let kernel = Path::new("/proc/sys/kernel/random/boot_id");
        if kernel.exists() {
            assert_eq!(read_boot_id(kernel).unwrap().len(), 36);
        }
    }
}
