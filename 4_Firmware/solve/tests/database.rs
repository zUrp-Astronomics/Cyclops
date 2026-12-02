// SOURCE: cyclops — 4_Firmware/solve/tests/database.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #228: the thread count; 2026-10-21, #321: its bound, the
// machine's available parallelism)
// STATUS: active

//! The database is loaded from a file, and only if it is the file its record describes; the
//! parameters are checked when the solver is made.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use cyclops_solve::solver::{DEFAULT_THREADS, LoadError, Params, Solver, max_threads};
use cyclops_stardb::{record_path, test_base_path};

fn scratch(test: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("solve-database-{test}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A copy of the test base and its record in `dir`.
fn copy_test_base(dir: &std::path::Path) -> PathBuf {
    let database = dir.join("copy.t3db");
    fs::copy(test_base_path(), &database).unwrap();
    fs::copy(record_path(&test_base_path()), record_path(&database)).unwrap();
    database
}

#[test]
fn the_test_base_loads_with_its_band() {
    let solver = Solver::load(&test_base_path(), Params::default()).unwrap();
    let (min, max) = solver.band_deg();
    assert!(
        (min - 20.0).abs() < 1e-4 && (max - 24.0).abs() < 1e-4,
        "{min}..{max}"
    );
    assert_eq!(solver.database().star_catalog.len(), 13_861);
    assert_eq!(solver.params(), &Params::default());
}

#[test]
fn a_database_without_its_record_is_refused() {
    let dir = scratch("no-record");
    let database = copy_test_base(&dir);
    fs::remove_file(record_path(&database)).unwrap();
    assert!(matches!(
        Solver::load(&database, Params::default()),
        Err(LoadError::Io { path, .. }) if path == record_path(&database)
    ));
}

#[test]
fn a_damaged_database_is_refused() {
    let dir = scratch("damaged");
    let database = copy_test_base(&dir);
    let mut bytes = fs::read(&database).unwrap();
    bytes[1000] ^= 0x10;
    fs::write(&database, &bytes).unwrap();
    assert!(matches!(
        Solver::load(&database, Params::default()),
        Err(LoadError::Database { .. })
    ));
    // Cut short, as a copy interrupted by a power cut would leave it.
    fs::write(&database, &bytes[..bytes.len() / 2]).unwrap();
    assert!(matches!(
        Solver::load(&database, Params::default()),
        Err(LoadError::Database { .. })
    ));
}

#[test]
fn a_missing_database_is_refused() {
    let dir = scratch("missing");
    let database = copy_test_base(&dir);
    fs::remove_file(&database).unwrap();
    assert!(matches!(
        Solver::load(&database, Params::default()),
        Err(LoadError::Io { path, .. }) if path == database
    ));
}

#[test]
fn a_garbled_record_is_refused() {
    let dir = scratch("garbled");
    let database = copy_test_base(&dir);
    fs::write(record_path(&database), "not a record\n").unwrap();
    assert!(matches!(
        Solver::load(&database, Params::default()),
        Err(LoadError::Record { .. })
    ));
}

#[test]
fn meaningless_parameters_are_refused() {
    let zero_budget = Params {
        time_budget: Duration::ZERO,
        ..Params::default()
    };
    assert!(matches!(
        Solver::load(&test_base_path(), zero_budget),
        Err(LoadError::Params(_))
    ));
    let mut bad_validity = Params::default();
    bad_validity.validity.field_tolerance = f32::NAN;
    assert!(matches!(
        Solver::load(&test_base_path(), bad_validity),
        Err(LoadError::Params(_))
    ));
}

#[test]
fn the_thread_count_is_one_by_default_and_bounded_by_the_machine_cores() {
    assert_eq!(Params::default().threads, DEFAULT_THREADS);
    assert_eq!(DEFAULT_THREADS, 1);
    // The bound is this machine's available parallelism, read from the system (#321): not a
    // number the solver chose.
    let max = max_threads();
    assert_eq!(
        max,
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    );
    for threads in [1, max] {
        let params = Params {
            threads,
            ..Params::default()
        };
        let solver = Solver::load(&test_base_path(), params)
            .unwrap_or_else(|e| panic!("{threads} threads: {e}"));
        assert_eq!(solver.params().threads, threads);
    }
    for threads in [0, max + 1] {
        let params = Params {
            threads,
            ..Params::default()
        };
        match Solver::load(&test_base_path(), params) {
            Err(LoadError::Params(reason)) => {
                assert!(reason.contains(&format!("from 1 to {max}")), "{reason}");
            }
            other => panic!("{threads} threads: {:?}", other.err()),
        }
    }
}
