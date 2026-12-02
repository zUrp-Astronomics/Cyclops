// SOURCE: cyclops — 4_Firmware/fusion/tests/fallback.rs, the fallback on the absolute alone
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The fallback: without a relative, the absolute alone, marked, with its covariance and its
//! latency; a relative before any anchor refused, then anchored on an absolute; the relative lost
//! then back, without a jump, on the same reference and on a new one.

mod common;

use common::{ARCSEC, Sky, add, add_cov, assert_chi2_2, config, nees, sub};
use cyclops_fusion::{Error, Fusion, Source, Verdict};

/// Without a relative, the aim is the absolute itself — its position, its covariance, its date —
/// marked `Source::Absolute` with its latency, before any anchor as after it; b̂ is not touched.
#[test]
fn without_a_relative_the_absolute_alone_is_returned_with_its_latency() {
    let mut fusion = Fusion::new(config()).unwrap();
    let mut sky = Sky::new(31);
    for round in 0..2 {
        let mut seen = 0;
        while seen < 5 {
            let s = sky.next();
            let Some(a) = s.absolute else { continue };
            let bias = fusion.bias();
            let out = fusion.frame(None, Some(&a)).unwrap();
            assert_eq!(out.date, a.measure.date);
            assert_eq!(out.position, a.measure.position);
            assert_eq!(out.covariance, a.measure.covariance);
            assert_eq!(out.source, Source::Absolute { latency: 0.35 });
            assert_eq!(out.verdict, Verdict::Fallback);
            assert_eq!(fusion.bias(), bias);
            seen += 1;
        }
        if round == 0 {
            // Anchor b̂ with a pair, then fall back again.
            let s = loop {
                let s = sky.next();
                if s.absolute.is_some() {
                    break s;
                }
            };
            let out = fusion
                .frame(Some(&s.relative), s.absolute.as_ref())
                .unwrap();
            assert_eq!(out.verdict, Verdict::Anchored);
        }
    }
}

/// A relative before any b̂ has no place in the sky: refused. An absolute alone is returned; ring
/// 2 then anchors its reference on it (its relative there, measured), and the relatives after it
/// are fused.
#[test]
fn a_relative_before_any_anchor_is_refused_then_anchored_on_an_absolute() {
    let mut fusion = Fusion::new(config()).unwrap();
    let mut sky = Sky::new(32);
    let s = sky.next();
    assert_eq!(
        fusion.frame(Some(&s.relative), None),
        Err(Error::NotAnchored)
    );
    let out = fusion.frame(None, s.absolute.as_ref()).unwrap();
    assert_eq!(out.verdict, Verdict::Fallback);
    let anchor = sky.remeasure(&s, &s.bias);
    fusion.rereference(&anchor).unwrap();
    let bias = fusion.bias().unwrap();
    assert_eq!(bias.position, sub(&out.position, &anchor.position));
    assert_eq!(
        bias.covariance,
        add_cov(&out.covariance, &anchor.covariance)
    );
    for _ in 0..30 {
        let t = sky.next();
        let out = fusion
            .frame(Some(&t.relative), t.absolute.as_ref())
            .unwrap();
        assert_eq!(out.source, Source::Fused);
        assert!(nees(&sub(&out.position, &t.aim), &out.covariance) < 25.0);
    }
}

/// One seed: 120 s fused, then the relative lost for 60 s (only the frames with an absolute come,
/// alone), then back. With `new_reference`, it comes back against another reference (800″ away),
/// and ring 2 anchors it on the last absolute; without, on the same reference, b̂ kept. Returns the
/// NEES of the last fallback aim, of the first fused aim after it, and of the step between them —
/// on the same reference under `Σ_last + Σ_first` (their errors are independent: b̂ took nothing
/// from the absolutes of the gap); on a new one under `2Σ_r + q·dt·I` (below).
fn lost_then_back(seed: u64, new_reference: bool) -> [f64; 3] {
    let config = config();
    let mut fusion = Fusion::new(config).unwrap();
    let mut sky = Sky::new(seed);
    for _ in 0..1201 {
        let s = sky.next();
        fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
    }
    let bias = fusion.bias().unwrap();
    let mut last = None;
    for _ in 0..600 {
        let s = sky.next();
        if let Some(a) = s.absolute {
            let out = fusion.frame(None, Some(&a)).unwrap();
            assert_eq!(out.verdict, Verdict::Fallback);
            last = Some((s, out));
        }
    }
    assert_eq!(fusion.bias(), Some(bias));
    let (s, last) = last.unwrap();
    if new_reference {
        let away = [800.0 * ARCSEC, 800.0 * ARCSEC];
        let anchor = sky.remeasure(&s, &add(&s.bias, &away));
        fusion.rereference(&anchor).unwrap();
        sky.bias = add(&sky.bias, &away);
    }
    let t = sky.next();
    assert!(t.absolute.is_none());
    let first = fusion.frame(Some(&t.relative), None).unwrap();
    assert_eq!(first.source, Source::Fused);
    if !new_reference {
        // b̂ kept, its covariance grown by the drift of the whole gap.
        let grown = config.drift_density * (t.date - bias.date);
        let p = add_cov(&bias.covariance, &[[grown, 0.0], [0.0, grown]]);
        assert_eq!(first.covariance, add_cov(&t.relative.covariance, &p));
    }
    let step = sub(&sub(&first.position, &last.position), &sub(&t.aim, &s.aim));
    let step_cov = if new_reference {
        // Both errors carry the last absolute's noise, which cancels: the step is that of two
        // relatives in the new reference (the anchor's and this frame's) and of the drift.
        let r = sky.relative_cov;
        let walk = config.drift_density * (t.date - s.date);
        [
            [2.0 * r[0][0] + walk, 2.0 * r[0][1]],
            [2.0 * r[1][0], 2.0 * r[1][1] + walk],
        ]
    } else {
        add_cov(&last.covariance, &first.covariance)
    };
    [
        nees(&sub(&last.position, &s.aim), &last.covariance),
        nees(&sub(&first.position, &t.aim), &first.covariance),
        nees(&step, &step_cov),
    ]
}

/// The relative lost for 60 s then back on the same reference, over 1 000 seeds: the fallback
/// aims, the first fused aim after it and the step between them follow their χ²(2): no jump
/// beyond the covariances.
#[test]
fn the_relative_lost_then_back_returns_without_a_jump() {
    let runs: Vec<[f64; 3]> = (0..1000)
        .map(|seed| lost_then_back(300_000 + seed, false))
        .collect();
    let column = |i: usize| runs.iter().map(|r| r[i]).collect::<Vec<_>>();
    assert_chi2_2("the last fallback aim", &column(0));
    assert_chi2_2("the first fused aim back", &column(1));
    assert_chi2_2("the step from the fallback to the fused aim", &column(2));
}

/// The same, the relative back against a new reference, anchored on the last absolute: the first
/// fused aim, and the step from the fallback to it, follow their χ²(2).
#[test]
fn the_relative_back_on_a_new_reference_returns_without_a_jump() {
    let runs: Vec<[f64; 3]> = (0..1000)
        .map(|seed| lost_then_back(400_000 + seed, true))
        .collect();
    let column = |i: usize| runs.iter().map(|r| r[i]).collect::<Vec<_>>();
    assert_chi2_2("the first fused aim back", &column(1));
    assert_chi2_2("the step from the fallback to the fused aim", &column(2));
}
