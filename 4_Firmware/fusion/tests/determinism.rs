// SOURCE: cyclops — 4_Firmware/fusion/tests/determinism.rs, two identical runs are identical
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Two runs of the same frames give the same outputs bit for bit, through every path of the fusion:
//! the anchoring, the agreed pairs, the relatives alone, an aberrant solution, an aberrant
//! registration designated, a change of reference, the fallback, the return; and a copy taken in
//! the middle continues as the original.

mod common;

use common::{ARCSEC, Sky, add};
use cyclops_fusion::{Aim, Fusion, Measure, Source, Verdict};

/// Every bit of an aim, and of b̂ after it.
fn bits(aim: &Aim, fusion: &Fusion) -> Vec<u64> {
    let mut out = vec![aim.date.to_bits()];
    out.extend(aim.position.iter().map(|v| v.to_bits()));
    out.extend(aim.covariance.iter().flatten().map(|v| v.to_bits()));
    match aim.source {
        Source::Fused => out.push(0),
        Source::Absolute { latency } => out.extend([1, latency.to_bits()]),
    }
    match aim.verdict {
        Verdict::Relative => out.push(10),
        Verdict::Anchored => out.push(11),
        Verdict::Agreed { distance } => out.extend([12, distance.to_bits()]),
        Verdict::AbsoluteRejected { distance } => out.extend([13, distance.to_bits()]),
        Verdict::RelativeFaulty { distance } => out.extend([14, distance.to_bits()]),
        Verdict::Fallback => out.push(15),
    }
    if let Some(b) = fusion.bias() {
        out.push(b.date.to_bits());
        out.extend(b.position.iter().map(|v| v.to_bits()));
        out.extend(b.covariance.iter().flatten().map(|v| v.to_bits()));
    }
    out
}

/// The scenario: 200 s of a seeded sky, an aberrant solution at 60 s, a registration wrong by 20″
/// from 100 s until it is designated, then a new reference anchored on that frame, the relative
/// lost from 140 s to 160 s. Returns the bits of every output, and a copy of the fusion at 120 s
/// with the bits it produced after it.
fn run(copy_at: f64) -> (Vec<u64>, Vec<u64>) {
    let mut fusion = Fusion::new(common::config()).unwrap();
    let mut sky = Sky::new(42);
    let start = sky.date;
    let mut all = Vec::new();
    let mut copy: Option<Fusion> = None;
    let mut from_copy = Vec::new();
    let shift = [20.0 * ARCSEC, -12.0 * ARCSEC];
    let mut shifted = false;
    let mut faulty_seen = false;
    let mut kinds = [0usize; 6];
    for _ in 0..2000 {
        let s = sky.next();
        let t = s.date - start;
        let mut relative = Some(s.relative);
        let mut absolute = s.absolute;
        if (t - 60.0).abs() < 1e-6
            && let Some(a) = absolute.as_mut()
        {
            a.measure.position[0] += 30.0 * ARCSEC;
        }
        if t >= 100.0 && !faulty_seen {
            shifted = true;
        }
        if shifted && let Some(r) = relative.as_mut() {
            r.position = add(&r.position, &shift);
        }
        if (140.0..160.0).contains(&t) {
            relative = None;
            if absolute.is_none() {
                continue;
            }
        }
        let frames: Vec<&mut Fusion> = match copy.as_mut() {
            Some(c) => vec![&mut fusion, c],
            None => vec![&mut fusion],
        };
        let mut outs = Vec::new();
        for f in frames {
            let out = f.frame(relative.as_ref(), absolute.as_ref()).unwrap();
            outs.push((out, bits(&out, f)));
        }
        let (out, b) = outs[0].clone();
        all.extend(&b);
        if let Some((_, c)) = outs.get(1) {
            from_copy.extend(c);
            assert_eq!(&b, c);
        }
        kinds[match out.verdict {
            Verdict::Relative => 0,
            Verdict::Anchored => 1,
            Verdict::Agreed { .. } => 2,
            Verdict::AbsoluteRejected { .. } => 3,
            Verdict::RelativeFaulty { .. } => 4,
            Verdict::Fallback => 5,
        }] += 1;
        if let Verdict::RelativeFaulty { .. } = out.verdict {
            faulty_seen = true;
            shifted = false;
            // The new reference is this frame: the relatives after it are against it.
            let anchor = Measure {
                date: out.date,
                position: [0.0, 0.0],
                covariance: [[0.0; 2]; 2],
            };
            fusion.rereference(&anchor).unwrap();
            if let Some(c) = copy.as_mut() {
                c.rereference(&anchor).unwrap();
            }
            sky.bias = out.position;
        }
        if copy.is_none() && t >= copy_at {
            copy = Some(fusion.clone());
        }
    }
    assert!(
        kinds.iter().all(|&k| k > 0),
        "a path is not played: {kinds:?}"
    );
    (all, from_copy)
}

#[test]
fn two_identical_runs_are_identical_bit_for_bit() {
    let (a, copy_a) = run(120.0);
    let (b, copy_b) = run(120.0);
    assert_eq!(a, b);
    assert_eq!(copy_a, copy_b);
    assert!(!copy_a.is_empty());
}
