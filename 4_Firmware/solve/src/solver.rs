// SOURCE: cyclops — 4_Firmware/solve/src/solver.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: the thread count and the solver's pool;
// #268: `process_jpeg` gone, to the corpus)
// STATUS: active

//! The processing of one image: extraction, solve, validity, under one time bound.
//!
//! **The time bound.** [`Params::time_budget`] covers the whole processing of an image, from the
//! raw frame (or the luminance image) to the outcome:
//! - the conversion and the extraction have no clock of their own; they run in time proportional
//!   to the pixel count, which [`MAX_PIXELS`](crate::image::MAX_PIXELS) bounds. Once they are
//!   done, a budget already spent is a [`Failure::Timeout`] at the extraction stage, and the
//!   solver does not run;
//! - the solver is given what remains of the budget as its own wall-clock timeout
//!   (`SolveConfig::solve_timeout_ms`), which it checks every 256 patterns tried;
//! - an outcome reached after the budget, whatever it is, is a [`Failure::Timeout`] at the solve
//!   stage: a solution found late is not returned.
//!
//! So the processing never returns a solution past its budget, and the overrun of a call is at
//! most one extraction of the largest image, or one batch of the solver's clock checks. What the
//! extraction of a full IMX477 frame costs on the Pi is for the measurement to tell, and sets the
//! budget's floor there.
//!
//! The budget is measured on the solver's [`Clock`]: the wall clock, unless
//! [`Solver::with_clock`] gives it another, as the tests of the time bound do so that their
//! verdict does not depend on the machine's speed. The solver's own timeout is tetra3's wall
//! clock, given what that clock says is left. [`NO_TIME_BOUND`] is a budget that never binds.
//!
//! **The threads.** tetra3 is built with its `parallel` feature: its extraction, and the check of a
//! database at its loading, run on rayon. How many threads they get is [`Params::threads`], 1 by
//! default: on the Pi the camera, the liaison and the other processes share the four cores with
//! the solver, and the share is for a measurement to decide. The solver builds a rayon pool of
//! its own, of that size, and every call into tetra3 — the database's check in [`Solver::load`],
//! the extraction and the solve of every image — runs inside it (`ThreadPool::install`): nothing
//! falls into rayon's global pool, and numeris, which sizes its parallel threshold on the pool it
//! runs in, sees the same count. The results do not depend on it (`tests/threads.rs`).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cyclops_capture::frame_file::FrameHeader;
use cyclops_stardb::record::{Mismatch, Record, RecordError};
use cyclops_stardb::record_path;
use rayon::{ThreadPool, ThreadPoolBuilder};
use tetra3::{
    Centroid, CentroidExtractionConfig, CentroidExtractor, SolveConfig, SolveStatus, SolverDatabase,
};

use crate::image::Image;
use crate::outcome::{Failure, Outcome, Quality, Solution, Stage};
use crate::validity::Validity;

/// The default time bound of one image: tetra3's own default solve timeout. A starting value:
/// the measurement on the Pi is to set the final one.
pub const DEFAULT_TIME_BUDGET: Duration = Duration::from_millis(5000);

/// A time bound that never binds: the largest [`Params::time_budget`]. The solver's wall-clock
/// timeout is then beyond any run, and a search ends on its own — a match, every pattern tried,
/// or tetra3's backstop of ten million patterns (`SolveConfig::max_patterns_checked`), a count,
/// the same on every machine. For the runs whose verdict must not depend on the machine's speed:
/// the tests whose property is not the time bound, and the real corpus (`4_Firmware/corpus/`).
pub const NO_TIME_BOUND: Duration = Duration::MAX;

/// The clock the time bound is measured on (module documentation): a monotonic reading, the time
/// since an origin of its own. A solver reads it at the start of an image, at the end of its
/// extraction, at the start and at the end of its search, in that order.
pub type Clock = Box<dyn FnMut() -> Duration + Send>;

/// The wall clock, from the instant it is made.
fn wall_clock() -> Clock {
    let origin = Instant::now();
    Box::new(move || origin.elapsed())
}

/// The default thread count of the solver: one (module documentation).
pub const DEFAULT_THREADS: usize = 1;

/// The largest thread count this machine takes: its available parallelism
/// (`std::thread::available_parallelism`), or 1 if the system does not tell it.
pub fn max_threads() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

/// Checks a thread count: from 1 to [`max_threads`]. The refusal says the bound.
pub fn check_threads(threads: usize) -> Result<(), String> {
    let max = max_threads();
    if (1..=max).contains(&threads) {
        Ok(())
    } else {
        Err(format!(
            "{threads} threads: the thread count must be from 1 to {max}, this machine's cores"
        ))
    }
}

/// Radians to arcseconds.
const ARCSEC_PER_RAD: f64 = 180.0 * 3600.0 / std::f64::consts::PI;

/// The parameters of a resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub validity: Validity,
    /// The time bound of the processing of one image (module documentation).
    pub time_budget: Duration,
    /// The threads of the extraction and of the database's check, from 1 to [`max_threads`]
    /// (module documentation).
    pub threads: usize,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            validity: Validity::default(),
            time_budget: DEFAULT_TIME_BUDGET,
            threads: DEFAULT_THREADS,
        }
    }
}

/// Why a solver cannot be made.
#[derive(Debug)]
pub enum LoadError {
    Io {
        path: PathBuf,
        error: io::Error,
    },
    /// The record next to the database cannot be read.
    Record {
        path: PathBuf,
        error: RecordError,
    },
    /// The database is not the file its record describes, or tetra3 cannot load it.
    Database {
        path: PathBuf,
        mismatch: Mismatch,
    },
    /// The parameters are refused.
    Params(String),
    /// The solver's thread pool cannot be made.
    ThreadPool(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            LoadError::Record { path, error } => write!(f, "{}: {error}", path.display()),
            LoadError::Database { path, mismatch } => write!(f, "{}: {mismatch}", path.display()),
            LoadError::Params(reason) => write!(f, "parameters refused: {reason}"),
            LoadError::ThreadPool(reason) => write!(f, "thread pool: {reason}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// A loaded database and the parameters of resolution.
pub struct Solver {
    database: SolverDatabase,
    /// The record the database was checked against at its loading.
    record: Record,
    params: Params,
    /// tetra3's extractor keeps its working buffers between images; they are sized for the
    /// largest image seen, at most [`MAX_PIXELS`](crate::image::MAX_PIXELS).
    extractor: CentroidExtractor,
    /// The pool every call into tetra3 runs in, of [`Params::threads`] threads.
    pool: ThreadPool,
    /// What the time bound is measured on.
    clock: Clock,
}

impl Solver {
    /// Loads the database at `path`, checked against its record (the same path with the
    /// `.record` extension) as `cyclops-stardb check` does: a database whose size, SHA-256,
    /// pinned inputs or properties differ from its record is refused. Nothing is downloaded.
    ///
    /// The solver's pool is made first, and the database's check runs in it.
    pub fn load(path: &Path, params: Params) -> Result<Solver, LoadError> {
        params
            .validity
            .check_parameters()
            .map_err(LoadError::Params)?;
        if params.time_budget.is_zero() {
            return Err(LoadError::Params("the time budget is zero".into()));
        }
        check_threads(params.threads).map_err(LoadError::Params)?;
        let pool = ThreadPoolBuilder::new()
            .num_threads(params.threads)
            .thread_name(|index| format!("cyclops-solve-{index}"))
            .build()
            .map_err(|error| LoadError::ThreadPool(error.to_string()))?;
        let record_file = record_path(path);
        let text = fs::read_to_string(&record_file).map_err(|error| LoadError::Io {
            path: record_file.clone(),
            error,
        })?;
        let record = Record::parse(&text).map_err(|error| LoadError::Record {
            path: record_file,
            error,
        })?;
        let bytes = fs::read(path).map_err(|error| LoadError::Io {
            path: path.to_path_buf(),
            error,
        })?;
        let database =
            pool.install(|| record.check(&bytes))
                .map_err(|mismatch| LoadError::Database {
                    path: path.to_path_buf(),
                    mismatch,
                })?;
        Ok(Solver {
            database,
            record,
            params,
            extractor: CentroidExtractor::new(),
            pool,
            clock: wall_clock(),
        })
    }

    /// The same solver, its time bound measured on `clock` instead of the wall clock.
    pub fn with_clock(mut self, clock: Clock) -> Solver {
        self.clock = clock;
        self
    }

    /// The threads of the solver's pool, as rayon counts them inside it: [`Params::threads`].
    pub fn pool_threads(&self) -> usize {
        self.pool.install(rayon::current_num_threads)
    }

    pub fn params(&self) -> &Params {
        &self.params
    }

    pub fn database(&self) -> &SolverDatabase {
        &self.database
    }

    /// The database's record, which the database's bytes were checked against at its loading:
    /// its SHA-256 is the database's, its catalogue the one the database was generated from.
    pub fn record(&self) -> &Record {
        &self.record
    }

    /// The band of horizontal fields of view the database solves, degrees.
    pub fn band_deg(&self) -> (f64, f64) {
        let props = &self.database.props;
        (
            f64::from(props.min_fov_rad).to_degrees(),
            f64::from(props.max_fov_rad).to_degrees(),
        )
    }

    /// Processes a raw frame (`frame_file::parse`), whose expected horizontal field of view is
    /// `expected_field_deg`. The conversion to luminance counts in the extraction time.
    pub fn process_frame(
        &mut self,
        header: &FrameHeader,
        data: &[u8],
        expected_field_deg: f64,
    ) -> Outcome {
        let start = (self.clock)();
        let timestamp = Some(header.metadata.sensor_timestamp_ns);
        if let Err(failure) = self.check_field(expected_field_deg) {
            return not_extracted(timestamp, Duration::ZERO, failure);
        }
        match Image::from_frame(header, data) {
            Ok(image) => self.run(start, &image, expected_field_deg),
            Err(error) => {
                let spent = (self.clock)().saturating_sub(start);
                not_extracted(timestamp, spent, Failure::Image(error))
            }
        }
    }

    /// Processes a luminance image whose expected horizontal field of view is
    /// `expected_field_deg`.
    pub fn process(&mut self, image: &Image, expected_field_deg: f64) -> Outcome {
        let start = (self.clock)();
        if let Err(failure) = self.check_field(expected_field_deg) {
            return not_extracted(image.sensor_timestamp_ns(), Duration::ZERO, failure);
        }
        self.run(start, image, expected_field_deg)
    }

    /// The stars tetra3's extraction finds in `image`, at its default configuration, in the
    /// solver's pool: what [`Solver::process`] solves from, in its order (brightest first).
    pub fn extract(&mut self, image: &Image) -> Result<Vec<Centroid>, String> {
        let Solver {
            pool, extractor, ..
        } = self;
        pool.install(|| extract(extractor, image))
    }

    /// The expected field must be in the database's band: a database is valid for its band only.
    fn check_field(&self, expected_deg: f64) -> Result<(), Failure> {
        let (min_deg, max_deg) = self.band_deg();
        if (min_deg..=max_deg).contains(&expected_deg) {
            Ok(())
        } else {
            Err(Failure::FieldOutsideDatabase {
                expected_deg,
                min_deg,
                max_deg,
            })
        }
    }

    /// The extraction and the solve of `image`, in the solver's pool.
    fn run(&mut self, start: Duration, image: &Image, expected_field_deg: f64) -> Outcome {
        let Solver {
            database,
            params,
            extractor,
            pool,
            clock,
            ..
        } = self;
        pool.install(|| {
            run(
                database,
                params,
                extractor,
                clock,
                start,
                image,
                expected_field_deg,
            )
        })
    }
}

/// tetra3's extraction, at its default configuration.
fn extract(extractor: &mut CentroidExtractor, image: &Image) -> Result<Vec<Centroid>, String> {
    extractor
        .extract_from_raw(
            image.pixels(),
            image.width(),
            image.height(),
            &CentroidExtractionConfig::default(),
        )
        .map(|result| result.centroids)
        .map_err(|error| error.to_string())
}

/// The processing of [`Solver::run`], called inside the solver's pool.
fn run(
    database: &SolverDatabase,
    params: &Params,
    extractor: &mut CentroidExtractor,
    clock: &mut Clock,
    start: Duration,
    image: &Image,
    expected_field_deg: f64,
) -> Outcome {
    let budget = params.time_budget;
    let validity = params.validity;
    let timestamp = image.sensor_timestamp_ns();

    let extracted = extract(extractor, image);
    let extraction = clock().saturating_sub(start);
    let centroids = match extracted {
        Ok(centroids) => centroids,
        Err(error) => {
            return not_extracted(timestamp, extraction, Failure::Extraction(error));
        }
    };
    let stars_extracted = centroids.len();
    let outcome = |solve: Option<Duration>, result| Outcome {
        sensor_timestamp_ns: timestamp,
        extraction,
        solve,
        stars_extracted,
        result,
    };
    if extraction >= budget {
        let failure = Failure::Timeout {
            stage: Stage::Extraction,
            elapsed: extraction,
            budget,
        };
        return outcome(None, Err(failure));
    }

    let expected_rad = expected_field_deg.to_radians();
    // Valid: the expected field is inside a database band, itself inside (0°, 180°).
    let mut config = SolveConfig::new(expected_rad as f32, image.width(), image.height());
    config.fov_max_error_rad = Some((expected_rad * f64::from(validity.field_tolerance)) as f32);
    config.match_threshold = validity.match_threshold;
    let remaining = budget - extraction;
    config.solve_timeout_ms = Some(u64::try_from(remaining.as_millis()).unwrap_or(u64::MAX));

    let solve_start = clock();
    let solved = database.solve_from_centroids(&centroids, &config);
    let solve_end = clock();
    let solve = Some(solve_end.saturating_sub(solve_start));
    let elapsed = solve_end.saturating_sub(start);
    let timeout = Failure::Timeout {
        stage: Stage::Solve,
        elapsed,
        budget,
    };
    if elapsed > budget {
        return outcome(solve, Err(timeout));
    }

    let result = match solved {
        Ok(found) => {
            let solution = convert(&found, image.height());
            let reasons = validity.check(&solution, expected_field_deg);
            if reasons.is_empty() {
                Ok(solution)
            } else {
                Err(Failure::Rejected { solution, reasons })
            }
        }
        Err(failure) => Err(match failure.status {
            SolveStatus::NoMatch => Failure::NoMatch,
            SolveStatus::Timeout => timeout,
            SolveStatus::TooFew => Failure::TooFewStars {
                extracted: stars_extracted,
            },
            SolveStatus::InvalidConfig => Failure::SolverConfig(
                config
                    .validate()
                    .err()
                    .map_or_else(|| "no reason given".to_string(), |e| e.to_string()),
            ),
        }),
    };
    outcome(solve, result)
}

fn not_extracted(timestamp: Option<u64>, extraction: Duration, failure: Failure) -> Outcome {
    Outcome {
        sensor_timestamp_ns: timestamp,
        extraction,
        solve: None,
        stars_extracted: 0,
        result: Err(failure),
    }
}

/// The solution as Cyclops reports it, from tetra3's.
fn convert(found: &tetra3::Solution, image_height: u32) -> Solution {
    // Centroid coordinates: origin at the image centre, +y down. A vertical line of the image
    // through its centre is a great circle (gnomonic projection, no distortion model), so the
    // bearing from the centre towards any point above it is the direction of the image's up.
    let (ra, dec) = found.pixel_to_world(0.0, 0.0);
    let (up_ra, up_dec) = found.pixel_to_world(0.0, -f64::from(image_height) / 4.0);
    let [_, sigma_xi, sigma_eta] = found.attitude_sigma_rad();
    Solution {
        ra_deg: ra,
        dec_deg: dec,
        roll_deg: position_angle_deg(ra, dec, up_ra, up_dec),
        field_deg: f64::from(found.fov_rad).to_degrees(),
        mirrored: found.parity_flip,
        matched_stars: found.num_matches,
        quality: Quality {
            false_match_probability: found.prob,
            rmse_arcsec: f64::from(found.rmse_rad) * ARCSEC_PER_RAD,
            p90_arcsec: f64::from(found.p90e_rad) * ARCSEC_PER_RAD,
            max_arcsec: f64::from(found.max_err_rad) * ARCSEC_PER_RAD,
            pointing_sigma_arcsec: sigma_xi.hypot(sigma_eta) * ARCSEC_PER_RAD,
        },
    }
}

/// Position angle of point 2 seen from point 1, from North through East, degrees in [0, 360).
pub fn position_angle_deg(ra1_deg: f64, dec1_deg: f64, ra2_deg: f64, dec2_deg: f64) -> f64 {
    let (dec1, dec2) = (dec1_deg.to_radians(), dec2_deg.to_radians());
    let delta_ra = (ra2_deg - ra1_deg).to_radians();
    let y = delta_ra.sin() * dec2.cos();
    let x = dec1.cos() * dec2.sin() - dec1.sin() * dec2.cos() * delta_ra.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}
