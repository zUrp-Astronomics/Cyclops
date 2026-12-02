// SOURCE: cyclops — 4_Firmware/actuator/tests/detection.rs, the tests of detection and their levels
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! The two tests of detection — a column's response, a spring — under their hypothesis and
//! against a true effect, at the default level and at a stricter one. The nominal level is not the
//! rate of false detections: each test is taken at the delay and time constants that fit best,
//! which raises it (the Davies effect). The rates are measured here on draws fixed in advance and
//! written in README, « The tests of detection », with their excess over the nominal; each test
//! holds what README says to its binomial tolerance.
//!
//! What a stricter level must do: detect less. For the column it is exact, draw by draw — its
//! level acts after the fit, which it leaves bit for bit the same, so a detection at the strict
//! level is one at the default. For the spring it is a rate: its level decides at the first pass
//! whether τ is fitted, so the fits differ.

mod common;

use common::{Scenario, per_seed};
use cyclops_actuator::{
    Axis, Direction, Error, Estimate, Identification, Levels, Param, Reason, identify,
};

use Axis::{Eta, Xi};
use Direction::{Falling, Rising};

/// The draws of each scenario under its hypothesis, fixed before any was made: 400, as #306
/// measured them, so that the two measures compare. At the column's rate, 8.7 %, the binomial σ of
/// the count is 5.3 of 31; at the spring's, 2.2 % over 1 600 springs, 5.9 of 35.
const DRAWS: u64 = 400;

/// The draws of each scenario with a true effect: 100, enough to tell a power of 0.8 or 0.9 from
/// one of a half at 10⁻⁴.
const POWER_DRAWS: u64 = 100;

/// The stricter level of the pair, for both tests: 10⁻⁴, 27 times stricter than the default. At
/// the default the false detections are about 30 over the draws; at 10⁻⁴ a test whose rate
/// followed its level would give none, and they are 2 for the column and 16 for the spring
/// (README): the fall is many σ of the counts. At 10⁻³, measured once over 1 000 draws without a
/// spring, the spring's fell from 106 to 75 of 4 000: at 400 draws, about 12 of 42, two σ — not
/// a fall one could tell from the noise.
const STRICT: f64 = 1e-4;

/// The two-sided normal quantile of 10⁻⁴, for the bands around the rates README writes.
const Z4: f64 = 3.891;

/// `count` of `n` is within 3.89 binomial σ of the rate `written`.
fn as_written(what: &str, count: usize, n: usize, written: f64) {
    let (m, s) = (
        n as f64 * written,
        (n as f64 * written * (1.0 - written)).sqrt(),
    );
    assert!(
        (count as f64 - m).abs() <= Z4 * s,
        "{what}: {count} of {n}, README says {written} ({m:.1} ± {s:.1})"
    );
}

fn run(sc: &Scenario, seed: u64, levels: &Levels) -> Result<Identification, Error> {
    identify(&sc.commands, &sc.measure(seed), &Scenario::domain(), levels)
}

fn reason(id: &Identification, p: Param) -> Option<Reason> {
    match id.estimate(p) {
        Estimate::NotIdentifiable(r) => Some(r),
        Estimate::Measured { .. } => None,
    }
}

/// Whether `column`'s response is detected at `level`, from the statistic returned; and that it is
/// what the reasons say.
fn column_detected(id: &Identification, column: Axis, level: f64) -> bool {
    let detected = id.column_test(column).is_some_and(|t| t.p_value <= level);
    let gains = [Xi, Eta].map(|row| Param::Gain { row, column });
    for g in gains {
        let r = reason(id, g);
        if detected {
            assert_ne!(r, Some(Reason::ColumnResponseNotDetected), "{g:?}");
        } else {
            assert!(r.is_some(), "{g:?} measured, the column not detected");
        }
    }
    detected
}

/// Whether the spring of `column` in `direction` is detected at `level`, from the statistic
/// returned; and that it is what τ's reason says.
fn spring_detected(id: &Identification, column: Axis, direction: Direction, level: f64) -> bool {
    let test = id.spring_test(column, direction).expect("played");
    let detected = test.p_value <= level;
    let tau = reason(id, Param::Tau(column, direction));
    assert_eq!(
        tau == Some(Reason::SpringNotDetected),
        !detected,
        "{column:?} {direction:?}: {test:?}, τ {tau:?}"
    );
    detected
}

/// η's response null: its gains are zero, its steps move nothing. ξ is the reference's.
fn null_column() -> Scenario {
    let mut sc = Scenario::reference();
    sc.truth.m[0][1] = 0.0;
    sc.truth.m[1][1] = 0.0;
    sc
}

#[test]
fn a_null_column_is_falsely_detected_at_its_measured_rate_and_less_at_a_stricter_level() {
    let sc = null_column();
    let strict = Levels {
        column: STRICT,
        ..Levels::default()
    };
    let draws = per_seed(DRAWS, |seed| {
        (run(&sc, seed, &Levels::default()), run(&sc, seed, &strict))
    });
    let (mut fitted, mut not_converged, mut at_default, mut at_strict) = (0, 0, 0, 0);
    for (seed, (default, stricter)) in (1..).zip(&draws) {
        let (id, ids) = match (default, stricter) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(Error::NotConverged { .. }), Err(Error::NotConverged { .. })) => {
                not_converged += 1;
                continue;
            }
            other => panic!("seed {seed}: {other:?}"),
        };
        fitted += 1;
        // The column's level acts after the fit: the statistic is the same, bit for bit.
        assert_eq!(id.column_test(Eta), ids.column_test(Eta), "seed {seed}");
        assert_eq!(id.fit, ids.fit, "seed {seed}");
        assert!(column_detected(id, Xi, Levels::DEFAULT), "seed {seed}");
        let (d, s) = (
            column_detected(id, Eta, Levels::DEFAULT),
            column_detected(ids, Eta, STRICT),
        );
        assert!(
            d || !s,
            "seed {seed}: detected at {STRICT}, not at the default"
        );
        at_default += usize::from(d);
        at_strict += usize::from(s);
    }
    eprintln!(
        "null column: {not_converged} of {DRAWS} NotConverged; of {fitted}, {at_default} detected \
         at {}, {at_strict} at {STRICT}",
        Levels::DEFAULT
    );
    as_written("NotConverged", not_converged, DRAWS as usize, 0.1075);
    as_written("false detections at the default", at_default, fitted, 0.087);
    assert!(
        at_strict < at_default,
        "{at_strict} at {STRICT}, {at_default} at the default"
    );
}

#[test]
fn without_springs_false_detections_come_at_their_measured_rate_and_less_at_a_stricter_level() {
    let mut sc = Scenario::reference();
    sc.truth.kappa = [[0.0; 2]; 2];
    let strict = Levels {
        spring: STRICT,
        ..Levels::default()
    };
    let draws = per_seed(DRAWS, |seed| {
        (run(&sc, seed, &Levels::default()), run(&sc, seed, &strict))
    });
    let (mut springs, mut not_converged, mut at_default, mut at_strict) = (0, 0, 0, 0);
    for (seed, pair) in (1..).zip(&draws) {
        for (result, level, count) in [
            (&pair.0, Levels::DEFAULT, &mut at_default),
            (&pair.1, STRICT, &mut at_strict),
        ] {
            let id = match result {
                Ok(id) => id,
                Err(Error::NotConverged { .. }) => {
                    not_converged += 1;
                    continue;
                }
                Err(e) => panic!("seed {seed}: {e:?}"),
            };
            for c in [Xi, Eta] {
                assert!(column_detected(id, c, Levels::DEFAULT), "seed {seed}");
                for s in [Rising, Falling] {
                    *count += usize::from(spring_detected(id, c, s, level));
                }
            }
        }
        springs += 4;
    }
    eprintln!(
        "no spring: {not_converged} NotConverged; of {springs} springs, {at_default} detected at \
         {}, {at_strict} at {STRICT}",
        Levels::DEFAULT
    );
    assert_eq!(not_converged, 0);
    as_written(
        "false detections at the default",
        at_default,
        springs,
        0.022,
    );
    assert!(
        at_strict < at_default,
        "{at_strict} at {STRICT}, {at_default} at the default"
    );
}

#[test]
fn a_weak_column_response_is_detected_at_its_measured_power() {
    // η stepped at 0.02″/s, a thousandth of the reference: its gains' χ² is about 24 on average,
    // above the default's quantile, 11.8.
    let mut sc = Scenario::reference();
    for c in sc.commands.iter_mut() {
        c.u[1] *= 1e-3;
    }
    let draws = per_seed(POWER_DRAWS, |seed| run(&sc, seed, &Levels::default()));
    let (mut fitted, mut detected) = (0, 0);
    for (seed, result) in (1..).zip(&draws) {
        let id = match result {
            Ok(id) => id,
            Err(Error::NotConverged { .. }) => continue,
            Err(e) => panic!("seed {seed}: {e:?}"),
        };
        fitted += 1;
        detected += usize::from(column_detected(id, Eta, Levels::DEFAULT));
    }
    eprintln!("weak column: {fitted} of {POWER_DRAWS} fitted, {detected} detected");
    as_written("detections", detected, fitted, 0.927);
}

#[test]
fn a_weak_spring_is_detected_at_its_measured_power() {
    // κ = 0.02 on the four springs, their τ the reference's.
    let mut sc = Scenario::reference();
    sc.truth.kappa = [[0.02; 2]; 2];
    let draws = per_seed(POWER_DRAWS, |seed| run(&sc, seed, &Levels::default()));
    let (mut springs, mut detected) = (0, 0);
    for (seed, result) in (1..).zip(&draws) {
        let id = result
            .as_ref()
            .unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
        for c in [Xi, Eta] {
            for s in [Rising, Falling] {
                springs += 1;
                detected += usize::from(spring_detected(id, c, s, Levels::DEFAULT));
            }
        }
    }
    eprintln!("weak spring: {detected} of {springs} detected");
    as_written("detections", detected, springs, 0.805);
}
