//! What the threads of the program share: the capture writes the frames, the solver and the saver
//! take them, the page reads everything and changes the settings, the site, the time and the
//! saving.
//!
//! One lock, [`Hub::shared`], held for a copy or a change, never for a computation, a file or a
//! child: none of the solver, the saver or the page's requests can hold the view. A new frame is
//! announced on [`Hub::frame_ready`], which the solver and the saver wait on.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

use crate::camlog::CamReport;
use crate::capture::{Settings, Shared};
use crate::save::SaveConfig;
use crate::solving::SolveConfig;

/// The raw frames kept in memory, the newest last: the one shown, and the few before it, for a
/// saving or a solver a little behind (2 MB each for the IMX296).
pub const RECENT: usize = 4;

/// The geometry of the frames `cam` writes, as the stream names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geometry {
    pub width: usize,
    pub height: usize,
    /// libcamera's name of the pixel format: the stream's `pixelformat=`, `R10_CSI2P` by default
    /// (the view reads no other).
    pub pixel_format: String,
}

impl Geometry {
    /// The bit depth of the pixel format: the digits of its name (`R10_CSI2P` → 10).
    pub fn bit_depth(&self) -> u32 {
        let digits: String = self
            .pixel_format
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok().filter(|&b| b > 0).unwrap_or(10)
    }
}

/// A raw frame, as `cam` wrote it, and what is known of it.
#[derive(Debug, Clone)]
pub struct RawFrame {
    /// Its rank among the frames this program read, from 1: unlike `cam`'s sequence, it does not
    /// start again with `cam`.
    pub id: u64,
    /// `cam`'s sequence: the sensor's frame counter, in the file's name.
    pub sequence: u64,
    /// When the program read it.
    pub at: Instant,
    /// The settings `cam` ran with.
    pub settings: Settings,
    pub bytes: Arc<Vec<u8>>,
    /// What the run of `cam` that wrote it says of its frames, its camera, its libcamera.
    pub report: Arc<Mutex<CamReport>>,
}

/// Everything the threads share, and what does not change.
#[derive(Debug)]
pub struct Hub {
    pub shared: Mutex<Shared>,
    /// Notified at each new frame.
    pub frame_ready: Condvar,
    pub geometry: Geometry,
    pub save: SaveConfig,
    /// `None`: no database given, no resolution.
    pub solve: Option<SolveConfig>,
    /// Whether a browser's time may set the Pi's clock (`--set-clock`).
    pub set_clock: bool,
    /// Where the site is kept.
    pub site_file: PathBuf,
}

impl Hub {
    /// Locks the shared state, a poisoned lock included (a thread that panicked leaves a usable
    /// state).
    pub fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A hub with nothing read yet.
    pub fn new(
        settings: Settings,
        geometry: Geometry,
        save: SaveConfig,
        solve: Option<SolveConfig>,
        set_clock: bool,
        site_file: PathBuf,
    ) -> Arc<Hub> {
        Arc::new(Hub {
            shared: Mutex::new(Shared::new(settings)),
            frame_ready: Condvar::new(),
            geometry,
            save,
            solve,
            set_clock,
            site_file,
        })
    }
}

/// Keeps `frame` among the recent ones, the oldest dropped.
pub fn keep(recent: &mut VecDeque<RawFrame>, frame: RawFrame) {
    if recent.len() == RECENT {
        recent.pop_front();
    }
    recent.push_back(frame);
}
