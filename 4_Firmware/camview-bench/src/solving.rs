//! The resolution of the frames, by `cyclops-solve` as it is (its library, its default parameters,
//! the database and the field given): on a thread of its own, **the newest frame each time the
//! previous resolution ends** — a slow resolution keeps the last result shown, with its age, and
//! never holds the view.
//!
//! The frame is solved as a `.cyraw` frame with the header a saving would give it
//! ([`crate::save::header`]): a saved frame, solved again by `cyclops-solve solve`, gives the same
//! solution.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cyclops_solve::outcome::Outcome;
use cyclops_solve::solver::{Params, Solver};

use crate::hub::{Hub, RawFrame};
use crate::save;

/// The database and the field.
#[derive(Debug, Clone, PartialEq)]
pub struct SolveConfig {
    /// The database (its record beside it, `.record`).
    pub db: PathBuf,
    /// The horizontal field of the lens on the sensor, degrees: the IMX296 behind the 16 mm,
    /// 17.84° (`solve/README.md`, "The database of the field").
    pub fov_deg: f64,
    /// The solver's threads ([`Params::threads`]), 1 by default as `cyclops-solve`'s.
    pub threads: usize,
    /// For the tests only (`--solve-pause-ms`): each result held this much longer, the solver busy
    /// meanwhile — a resolution slower than the frames, whatever the machine. Zero on the card.
    pub pause: Duration,
    /// The time bound of a resolution ([`Params::time_budget`]): `cyclops-solve`'s default on the
    /// card; none for the tests (`--no-time-bound`), whose verdict must not depend on the
    /// machine's speed.
    pub time_budget: Duration,
}

/// The last resolution.
#[derive(Debug, Clone)]
pub struct Solved {
    /// The frame solved: its id, `cam`'s sequence, when it was read.
    pub frame_id: u64,
    pub sequence: u64,
    pub frame_at: Instant,
    pub outcome: Outcome,
}

/// The solver's state.
#[derive(Debug, Clone, Default)]
pub struct SolveState {
    /// What the solver does, or why it does not.
    pub message: String,
    /// It is solving a frame.
    pub busy: bool,
    pub last: Option<Arc<Solved>>,
    /// Frames solved since the start.
    pub count: u64,
}

impl Solved {
    /// The time of the processing, extraction and solve.
    pub fn total(&self) -> Duration {
        self.outcome.extraction + self.outcome.solve.unwrap_or_default()
    }
}

/// Solves `frame` with `solver`.
pub fn solve(hub: &Hub, solver: &mut Solver, fov_deg: f64, frame: &RawFrame) -> Outcome {
    let report = frame
        .report
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let (header, _) = save::header(&hub.geometry, frame, &report);
    solver.process_frame(&header, &frame.bytes, fov_deg)
}

/// The solver's thread: loads the database, then solves the newest frame, forever. Without a
/// database, it says so and ends.
pub fn run(hub: &Hub) {
    let Some(config) = hub.solve.clone() else {
        hub.lock().solve.message =
            "no resolution: no database given (--db, /etc/default/camview-bench)".to_string();
        return;
    };
    hub.lock().solve.message = format!("loading the database {}", config.db.display());
    let params = Params {
        threads: config.threads,
        time_budget: config.time_budget,
        ..Params::default()
    };
    let started = Instant::now();
    let mut solver = match Solver::load(&config.db, params) {
        Ok(solver) => solver,
        Err(error) => {
            let message = format!("no resolution: the database is refused: {error}");
            eprintln!("{message}");
            hub.lock().solve.message = message;
            return;
        }
    };
    let (min, max) = solver.band_deg();
    let message = format!(
        "database {} ({min:.2}° to {max:.2}°), field {}°, loaded in {} ms",
        config.db.display(),
        config.fov_deg,
        started.elapsed().as_millis()
    );
    eprintln!("{message}");
    hub.lock().solve.message = message.clone();
    let mut last_id = 0;
    loop {
        let frame = {
            let mut state = hub.lock();
            loop {
                if let Some(newest) = state.recent.back()
                    && newest.id > last_id
                {
                    break newest.clone();
                }
                state = hub
                    .frame_ready
                    .wait_timeout(state, Duration::from_secs(1))
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
        };
        last_id = frame.id;
        hub.lock().solve.busy = true;
        let outcome = solve(hub, &mut solver, config.fov_deg, &frame);
        if !config.pause.is_zero() {
            std::thread::sleep(config.pause);
        }
        let solved = Solved {
            frame_id: frame.id,
            sequence: frame.sequence,
            frame_at: frame.at,
            outcome,
        };
        let mut state = hub.lock();
        state.solve.busy = false;
        state.solve.count += 1;
        state.solve.message = message.clone();
        state.solve.last = Some(Arc::new(solved));
    }
}
