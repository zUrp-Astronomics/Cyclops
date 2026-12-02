// SOURCE: cyclops — 4_Firmware/fusion/tests/reference.rs, the change of reference
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The change of reference: the new reference is anchored on the last aim returned, and the aim
//! stays continuous — exactly without noise, at the precision of the covariances with it; and the
//! test sees the jump a fusion that does not re-anchor would make.

mod common;

use common::{ARCSEC, Sky, add, assert_chi2_2, config, cov, nees, sub};
use cyclops_fusion::{Absolute, Fusion, Measure, Verdict};

/// Without noise: anchored on the last aim with an anchor of covariance zero (the new reference is
/// that frame), b̂ becomes that aim and its covariance that aim's; the last aim, re-expressed in the
/// new reference, is unchanged to the rounding, and the aims after it are the truth to the
/// rounding (aims of 10⁻³ rad, a rounding of 10⁻¹⁹ rad per operation: a tolerance of 10⁻¹⁵ rad,
/// 2·10⁻¹⁰″). The same frames without the change of reference are off by its 1 000″: the test sees
/// a jump.
#[test]
fn the_aim_is_continuous_across_a_change_of_reference_without_noise() {
    let c = cov(ARCSEC, 1.0, 1.0, 0.0);
    let b = [300.0 * ARCSEC, -200.0 * ARCSEC];
    let moved = [1000.0 * ARCSEC, 600.0 * ARCSEC];
    let b_new = add(&b, &moved);
    let relative = |date: f64, bias: &[f64; 2]| Measure {
        date,
        position: sub(&Sky::aim(date), bias),
        covariance: c,
    };
    let mut fusion = Fusion::new(config()).unwrap();
    let absolute = Absolute {
        measure: Measure {
            date: 0.0,
            position: Sky::aim(0.0),
            covariance: c,
        },
        latency: 0.0,
    };
    fusion
        .frame(Some(&relative(0.0, &b)), Some(&absolute))
        .unwrap();
    let mut last = None;
    for i in 1..=25 {
        last = Some(
            fusion
                .frame(Some(&relative(0.1 * i as f64, &b)), None)
                .unwrap(),
        );
    }
    let last = last.unwrap();
    let mut stale = fusion.clone();

    // The new reference is the last frame: its relative there is the truth against b_new.
    let anchor = Measure {
        date: last.date,
        position: sub(&Sky::aim(last.date), &b_new),
        covariance: [[0.0, 0.0], [0.0, 0.0]],
    };
    fusion.rereference(&anchor).unwrap();
    let bias = fusion.bias().unwrap();
    assert_eq!(bias.date, last.date);
    assert_eq!(bias.covariance, last.covariance);
    let again = sub(&add(&anchor.position, &bias.position), &last.position);
    assert!(
        again.iter().all(|e| e.abs() <= 4.0 * f64::EPSILON * 1e-2),
        "the last aim re-expressed moves by {again:?}"
    );
    for i in 26..=60 {
        let date = 0.1 * i as f64;
        let r = relative(date, &b_new);
        let out = fusion.frame(Some(&r), None).unwrap();
        let error = sub(&out.position, &Sky::aim(date));
        assert!(
            error.iter().all(|e| e.abs() <= 1e-15),
            "frame {i}: {error:?}"
        );
        // Without the change, the same relative is carried by the old b̂: off by the move.
        let wrong = stale.frame(Some(&r), None).unwrap();
        let jump = sub(&sub(&out.position, &wrong.position), &moved);
        assert!(jump.iter().all(|e| e.abs() <= 1e-15), "frame {i}: {jump:?}");
    }
}

/// With noise, over 1 000 seeds: the reference changes on a relative alone, after 120 s, for one
/// whose true bias is 600″ and 900″ away; ring 2 measures that frame against it (the anchor, of
/// the relative's covariance). The aims before and after the change, and after the next pair,
/// follow their χ²(2) against the truth; and the step across the change is the step of two
/// relatives, of covariance `2Σ_r + q·dt·I`, as without a change: it follows χ²(2) too.
#[test]
fn the_aim_is_continuous_across_a_change_of_reference_over_many_seeds() {
    let seeds = 1000;
    let config = config();
    let (mut before, mut after, mut paired, mut steps) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for seed in 0..seeds {
        let mut fusion = Fusion::new(config).unwrap();
        let mut sky = Sky::new(200_000 + seed);
        let mut s = sky.next();
        fusion
            .frame(Some(&s.relative), s.absolute.as_ref())
            .unwrap();
        let mut last = None;
        for _ in 0..1204 {
            s = sky.next();
            last = Some(
                fusion
                    .frame(Some(&s.relative), s.absolute.as_ref())
                    .unwrap(),
            );
        }
        let last = last.unwrap();
        assert_eq!(last.verdict, Verdict::Relative);
        before.push(nees(&sub(&last.position, &s.aim), &last.covariance));

        let away = [600.0 * ARCSEC, -900.0 * ARCSEC];
        let anchor = sky.remeasure(&s, &add(&s.bias, &away));
        fusion.rereference(&anchor).unwrap();
        sky.bias = add(&sky.bias, &away);

        let t = sky.next();
        let first = fusion.frame(Some(&t.relative), None).unwrap();
        after.push(nees(&sub(&first.position, &t.aim), &first.covariance));
        let step = sub(&sub(&first.position, &last.position), &sub(&t.aim, &s.aim));
        let walk = config.drift_density * (t.date - s.date);
        let r = sky.relative_cov;
        let step_cov = [
            [2.0 * r[0][0] + walk, 2.0 * r[0][1]],
            [2.0 * r[1][0], 2.0 * r[1][1] + walk],
        ];
        steps.push(nees(&step, &step_cov));
        loop {
            let u = sky.next();
            let out = fusion
                .frame(Some(&u.relative), u.absolute.as_ref())
                .unwrap();
            if u.absolute.is_some() {
                assert!(
                    matches!(out.verdict, Verdict::Agreed { .. }),
                    "{:?}",
                    out.verdict
                );
                paired.push(nees(&sub(&out.position, &u.aim), &out.covariance));
                break;
            }
        }
    }
    assert_chi2_2("the aim before the change", &before);
    assert_chi2_2("the aim after the change", &after);
    assert_chi2_2("the step across the change", &steps);
    assert_chi2_2("the aim of the next pair", &paired);
}
