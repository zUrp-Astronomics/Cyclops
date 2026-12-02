// SOURCE: cyclops — 4_Firmware/estim/tests/determinism.rs, the same inputs, the same state
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Two runs of the same inputs — the reference scenario, its closed loop, a window on the absolute
//! alone, a freeze, a gap — give the same outcomes and the same state, bit for bit, as does a
//! filter cloned halfway and fed the rest.

mod common;

use common::{Run, Scenario, Schedule};
use cyclops_estim::Outcome;

fn schedule() -> Schedule {
    Schedule {
        absolute: vec![(60.0, 90.0)],
        freezes: vec![(100.0, 110.0, 1)],
        gaps: vec![(130.0, 160.0)],
        ..Schedule::reference()
    }
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn outcome_bits(o: &Outcome) -> Vec<u64> {
    match o {
        Outcome::NoMeasurement => vec![0],
        Outcome::Accepted(i) | Outcome::Rejected(i) => {
            let mut v = vec![
                matches!(o, Outcome::Accepted(_)) as u64 + 1,
                i.nis.to_bits(),
            ];
            v.extend(i.nu.map(f64::to_bits));
            v.extend(i.covariance.iter().flatten().map(|x| x.to_bits()));
            v
        }
    }
}

fn play(seed: u64) -> (Vec<Vec<u64>>, Vec<u64>, Vec<u64>) {
    let mut run = Run::new(Scenario::reference(), schedule(), seed);
    let mut outcomes = Vec::new();
    run.play(200.0, |_, seen| outcomes.push(outcome_bits(&seen.outcome)));
    (
        outcomes,
        bits(run.filter.mean()),
        bits(run.filter.covariance()),
    )
}

#[test]
fn the_same_inputs_give_the_same_state_bit_for_bit() {
    let a = play(17);
    let b = play(17);
    assert!(a.0.len() > 900);
    assert_eq!(a, b);
    // Another seed differs: the comparison sees something.
    assert_ne!(a.1, play(18).1);
}

#[test]
fn a_clone_fed_the_same_steps_stays_the_same() {
    let mut run = Run::new(Scenario::reference(), schedule(), 19);
    run.play(100.0, |_, _| {});
    let mut clone = run.filter.clone();
    run.play(200.0, |_, seen| {
        clone.step(&seen.input).unwrap();
    });
    assert_eq!(bits(run.filter.mean()), bits(clone.mean()));
    assert_eq!(bits(run.filter.covariance()), bits(clone.covariance()));
}
