// SOURCE: cyclops — 4_Firmware/fusion/tests/guards.rs, the guards of the fusion
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The guards: an aberrant solution is rejected and leaves b̂ as if it had not come; isolated
//! aberrations are always blamed on the absolute; an aberrant registration, which persists, is
//! designated after N consistent disagreements, without touching b̂; and the gate's rate of false
//! alarms is `e^(−k²/2)`.

mod common;

use common::{ARCSEC, Sample, Sky, add, assert_chi2_2, config, nees, sub};
use cyclops_fusion::{Config, Error, Fusion, Measure, Source, Verdict};

/// Runs `frames` frames of the sky into the fusion, and returns the last sample.
fn settle(fusion: &mut Fusion, sky: &mut Sky, frames: usize) -> Sample {
    let mut last = None;
    for _ in 0..frames {
        let s = sky.next();
        fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
        last = Some(s);
    }
    last.unwrap()
}

/// The next frame that carries an absolute, the frames before it fused as they come.
fn next_pair(fusion: &mut Fusion, sky: &mut Sky) -> Sample {
    loop {
        let s = sky.next();
        if s.absolute.is_some() {
            return s;
        }
        fusion.frame(Some(&s.relative), None).unwrap();
    }
}

/// An aberrant solution (30″ off, σ_a 2″) is rejected, blamed on the absolute: the aim is
/// `r + b̂` as it was, and every output after it is the same, bit for bit, as if that frame had
/// come with no absolute — b̂ is not polluted at all.
#[test]
fn an_aberrant_solution_is_rejected_and_leaves_the_bias_as_if_it_had_not_come() {
    let mut fusion = Fusion::new(config()).unwrap();
    let mut sky = Sky::new(11);
    settle(&mut fusion, &mut sky, 1200);
    let mut clean = fusion.clone();

    let mut s = next_pair(&mut fusion, &mut sky);
    let bias = fusion.bias().unwrap();
    let mut wrong = s.absolute.unwrap();
    wrong.measure.position[0] += 30.0 * ARCSEC;
    let out = fusion.frame(Some(&s.relative), Some(&wrong)).unwrap();
    let Verdict::AbsoluteRejected { distance } = out.verdict else {
        panic!("{:?}", out.verdict);
    };
    assert!(distance > config().gate);
    assert_eq!(out.source, Source::Fused);
    assert_eq!(fusion.bias(), Some(bias));
    assert_eq!(out.position, add(&s.relative.position, &bias.position));

    // The clean fusion sees the same frames since the copy (the sky is seeded: a new sky of the
    // same seed draws them again), that frame without its absolute.
    let mut replay = Sky::new(11);
    for _ in 0..1200 {
        replay.next();
    }
    loop {
        let r = replay.next();
        if r.date == s.date {
            let expected = clean.frame(Some(&r.relative), None).unwrap();
            assert_eq!(expected.position, out.position);
            assert_eq!(expected.covariance, out.covariance);
            break;
        }
        clean.frame(Some(&r.relative), r.absolute.as_ref()).unwrap();
    }
    for _ in 0..600 {
        s = sky.next();
        let a = fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
        let b = clean.frame(Some(&s.relative), s.absolute.as_ref()).unwrap();
        assert_eq!(a, b);
        assert_eq!(fusion.bias(), clean.bias());
    }
}

/// Aberrant solutions that disagree with each other — ten in a row, alternately 30″ on either
/// side — are each blamed on the absolute, never on the relative: an absolute stands alone.
#[test]
fn isolated_aberrations_are_always_blamed_on_the_absolute() {
    let mut fusion = Fusion::new(config()).unwrap();
    let mut sky = Sky::new(12);
    settle(&mut fusion, &mut sky, 1200);
    let bias = fusion.bias().unwrap();
    for i in 0..10 {
        let s = next_pair(&mut fusion, &mut sky);
        let mut wrong = s.absolute.unwrap();
        wrong.measure.position[1] += if i % 2 == 0 { 30.0 } else { -30.0 } * ARCSEC;
        let out = fusion.frame(Some(&s.relative), Some(&wrong)).unwrap();
        assert!(
            matches!(out.verdict, Verdict::AbsoluteRejected { .. }),
            "aberration {i}: {:?}",
            out.verdict
        );
        assert_eq!(fusion.bias(), Some(bias));
    }
}

/// From a frame on, the registration is wrong by 20″ and stays so (the reference has moved
/// against the stars). The first N − 1 = 2 pairs are blamed on the absolute, the N-th designates
/// the relative: its aim is the absolute alone; b̂ never moved. A relative alone is then refused
/// until ring 2 changes the reference; anchored on that last aim, the fusion is right again, each
/// aim within 5 σ of the truth (a NEES below 25).
#[test]
fn an_aberrant_registration_is_designated_after_n_consistent_disagreements() {
    let config = config();
    let mut fusion = Fusion::new(config).unwrap();
    let mut sky = Sky::new(13);
    settle(&mut fusion, &mut sky, 1200);
    let bias = fusion.bias().unwrap();
    let shift = [20.0 * ARCSEC, -12.0 * ARCSEC];
    let shifted = |m: &Measure| Measure {
        position: add(&m.position, &shift),
        ..*m
    };

    let mut verdicts = Vec::new();
    let mut last = None;
    while verdicts.len() < config.confirmations as usize {
        let s = sky.next();
        let r = shifted(&s.relative);
        let out = fusion.frame(Some(&r), s.absolute.as_ref()).unwrap();
        assert_eq!(fusion.bias(), Some(bias));
        if s.absolute.is_some() {
            verdicts.push(out.verdict);
            last = Some((s, out));
        }
    }
    for v in &verdicts[..verdicts.len() - 1] {
        assert!(matches!(v, Verdict::AbsoluteRejected { .. }), "{v:?}");
    }
    let (designated, out) = last.unwrap();
    assert!(matches!(
        out.verdict,
        Verdict::RelativeFaulty { distance } if distance > config.gate
    ));
    let absolute = designated.absolute.unwrap();
    assert_eq!(
        out.source,
        Source::Absolute {
            latency: absolute.latency
        }
    );
    assert_eq!(out.position, absolute.measure.position);
    assert_eq!(out.covariance, absolute.measure.covariance);

    // The relative is ignored now: alone, it is refused; with an absolute, the absolute alone.
    let s = sky.next();
    assert_eq!(
        fusion.frame(Some(&shifted(&s.relative)), None),
        Err(Error::RelativeFaulty)
    );
    assert_eq!(fusion.bias(), Some(bias));
    let (designated, out) = loop {
        let s = sky.next();
        if let Some(a) = s.absolute {
            let out = fusion.frame(Some(&shifted(&s.relative)), Some(&a)).unwrap();
            assert_eq!(out.verdict, Verdict::Fallback);
            assert_eq!(out.source, Source::Absolute { latency: a.latency });
            assert_eq!(out.position, a.measure.position);
            assert_eq!(fusion.bias(), Some(bias));
            break (s, out);
        }
        assert_eq!(
            fusion.frame(Some(&shifted(&s.relative)), None),
            Err(Error::RelativeFaulty)
        );
    };

    // Ring 2 makes a new reference, of another true bias (here 500″ and 300″ away), and measures
    // the frame of the last aim against it: the anchor.
    let away = [500.0 * ARCSEC, 300.0 * ARCSEC];
    let anchor = sky.remeasure(&designated, &add(&designated.bias, &away));
    fusion.rereference(&anchor).unwrap();
    let b = fusion.bias().unwrap();
    assert_eq!(b.position, sub(&out.position, &anchor.position));
    // The frames after it, against that reference, which is right.
    sky.bias = add(&sky.bias, &away);
    for _ in 0..50 {
        let s = sky.next();
        let out = fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
        assert!(!matches!(
            out.verdict,
            Verdict::AbsoluteRejected { .. } | Verdict::RelativeFaulty { .. }
        ));
        assert!(nees(&sub(&out.position, &s.aim), &out.covariance) < 25.0);
    }
}

/// Under a consistent fusion the distance squared of a pair is χ²(2): a pair is beyond k with the
/// probability `e^(−k²/2)`, the false alarms of a gate at k. Over 4 000 seeds (the gate at 5,
/// which a consistent pair crosses with the probability 4·10⁻⁶, so that the fusion before it is
/// never edited by its own false alarms), the first pair after 120 s: the rates beyond 2 (13.5 %)
/// and 3 (1.1 %) are those, within 4 binomial standard deviations, and the distances squared
/// follow χ²(2).
#[test]
fn the_distance_of_a_pair_crosses_k_at_the_rate_of_its_law() {
    let seeds = 4000;
    let mut squares = Vec::new();
    for seed in 0..seeds {
        let mut fusion = Fusion::new(config()).unwrap();
        let mut sky = Sky::new(100_000 + seed);
        settle(&mut fusion, &mut sky, 1200);
        let s = next_pair(&mut fusion, &mut sky);
        let out = fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
        let Verdict::Agreed { distance } = out.verdict else {
            panic!("seed {seed}: {:?}", out.verdict);
        };
        squares.push(distance * distance);
    }
    for k in [2.0f64, 3.0] {
        let p = (-k * k / 2.0).exp();
        let rate = squares.iter().filter(|&&d2| d2 > k * k).count() as f64 / seeds as f64;
        let tol = 4.0 * (p * (1.0 - p) / seeds as f64).sqrt();
        println!("beyond k = {k}: {rate:.4}, expected {p:.4} ± {tol:.4}");
        assert!((rate - p).abs() <= tol);
    }
    assert_chi2_2("the distance squared of a pair", &squares);
}

/// The gate is the threshold of the distance, and it is tunable: a second pair built at a distance
/// of exactly 2.5 (isotropic covariances, no drift: `S = 2(σ_a² + σ_r²)·I`, the innovation of
/// norm `2.5·√S`) agrees with a gate at 2.5 or 3, and is rejected by a gate at 2 or 2.49.
#[test]
fn the_gate_is_the_tunable_threshold_of_the_distance() {
    let (sa, sr) = (2.0 * ARCSEC, 0.2 * ARCSEC);
    let iso = |s: f64| [[s * s, 0.0], [0.0, s * s]];
    let norm = 2.5 * (2.0 * (sa * sa + sr * sr)).sqrt();
    let nu = [norm * 0.6, -norm * 0.8];
    for (gate, agrees) in [(2.0, false), (2.49, false), (2.51, true), (3.0, true)] {
        let mut fusion = Fusion::new(Config {
            gate,
            drift_density: 0.0,
            ..config()
        })
        .unwrap();
        let pair = |date: f64, b: [f64; 2]| {
            (
                Measure {
                    date,
                    position: sub(&[0.0, 0.0], &b),
                    covariance: iso(sr),
                },
                cyclops_fusion::Absolute {
                    measure: Measure {
                        date,
                        position: [0.0, 0.0],
                        covariance: iso(sa),
                    },
                    latency: 0.0,
                },
            )
        };
        let (r, a) = pair(0.0, [0.0, 0.0]);
        fusion.frame(Some(&r), Some(&a)).unwrap();
        let (r, a) = pair(1.0, nu);
        let out = fusion.frame(Some(&r), Some(&a)).unwrap();
        let distance = match out.verdict {
            Verdict::Agreed { distance } if agrees => distance,
            Verdict::AbsoluteRejected { distance } if !agrees => distance,
            v => panic!("gate {gate}: {v:?}"),
        };
        assert!(
            (distance - 2.5).abs() <= 1e-12,
            "gate {gate}: distance {distance}"
        );
    }
}
