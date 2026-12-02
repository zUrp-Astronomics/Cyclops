// SOURCE: cyclops — 4_Firmware/camview-bench/src/frames.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#151)
// STATUS: active — bench tool, throwaway

//! The frames `cam` writes in the frames directory, one file each, `frame-<…>-<sequence>.bin`
//! (`cam --file=DIR/frame-#.bin`: `#` becomes the camera's and stream's names and the frame's
//! sequence, six digits).
//!
//! A file is written once, whole, then never again; the next frame goes to the next file. So a
//! file is **complete** when it has the size of a frame — a size learned from the first file that
//! has a successor, which `cam` wrote whole before it began the next. Every file older than the
//! newest complete one is deleted as soon as it is seen: the directory holds two frames at most
//! (4 MB of RAM for the IMX296), whatever the reader's pace.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The pattern given to `cam --file`, in the frames directory.
pub const PATTERN: &str = "frame-#.bin";

/// A frame file and its sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameFile {
    pub sequence: u64,
    pub path: PathBuf,
    pub size: u64,
}

/// The sequence of a file named by [`PATTERN`]: the last run of digits before `.bin`.
pub fn sequence(name: &str) -> Option<u64> {
    let stem = name.strip_prefix("frame-")?.strip_suffix(".bin")?;
    let digits = stem.len() - stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    stem[stem.len() - digits..].parse().ok()
}

/// The frame files of `dir`, by sequence.
pub fn list(dir: &Path) -> io::Result<Vec<FrameFile>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(sequence) = name.to_str().and_then(sequence) else {
            continue;
        };
        // A file deleted between the listing and its metadata is no longer a frame.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        files.push(FrameFile {
            sequence,
            path: entry.path(),
            size: metadata.len(),
        });
    }
    files.sort_by_key(|file| file.sequence);
    Ok(files)
}

/// Removes every frame file of `dir` (a new run of `cam` starts its sequence again).
pub fn clear(dir: &Path) -> io::Result<()> {
    for file in list(dir)? {
        let _ = fs::remove_file(&file.path);
    }
    Ok(())
}

/// The frames directory as the reader sees it: the size of a frame once learned, the newest
/// sequence seen.
#[derive(Debug, Default)]
pub struct Reader {
    pub frame_size: Option<u64>,
    pub last_read: Option<u64>,
    pub newest_seen: Option<u64>,
}

impl Reader {
    /// Forgets the sequences (a new run of `cam`); the frame's size stays, the mode does not
    /// change.
    pub fn restart(&mut self) {
        self.last_read = None;
        self.newest_seen = None;
    }

    /// The newest complete frame not read yet, and its bytes; the older files deleted. `None` when
    /// there is no new complete frame.
    pub fn next(&mut self, dir: &Path) -> io::Result<Option<(u64, Vec<u8>)>> {
        let files = list(dir)?;
        if let Some(last) = files.last() {
            self.newest_seen = Some(
                self.newest_seen
                    .map_or(last.sequence, |n| n.max(last.sequence)),
            );
        }
        if self.frame_size.is_none() && files.len() >= 2 {
            self.frame_size = Some(files[files.len() - 2].size);
        }
        let Some(size) = self.frame_size else {
            return Ok(None);
        };
        let Some(newest) = files.iter().rev().find(|file| file.size == size) else {
            return Ok(None);
        };
        for file in files.iter().filter(|file| file.sequence < newest.sequence) {
            let _ = fs::remove_file(&file.path);
        }
        if self.last_read.is_some_and(|last| newest.sequence <= last) {
            return Ok(None);
        }
        let bytes = match fs::read(&newest.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let _ = fs::remove_file(&newest.path);
        if bytes.len() as u64 != size {
            return Ok(None);
        }
        self.last_read = Some(newest.sequence);
        Ok(Some((newest.sequence, bytes)))
    }
}
