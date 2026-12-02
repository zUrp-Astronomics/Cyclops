// SOURCE: cyclops — 4_Firmware/law/tests/type2.rs, the type 2: a constant drift leaves no trail
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Under a constant drift (a ramp of position), the loop closed by the law and the tests'
//! observer does not trail: −d̂ is the integral action.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::Law;

/// 300 s to settle: the slowest pole of the loop is the observer's d̂, a few seconds
/// ([`windup_gain`] is 6.6 s); its transient has decayed by e^(−40) or more by then.
const SETTLE: usize = 2400;

/// Without noise, the deviation tends to 0: after the settling, |e| ≤ 10⁻¹⁵ rad on each axis.
/// The tolerance: the terms of a step are about h·|d| ≈ 3·10⁻⁷ rad, their rounding a few 10⁻²³
/// rad, and the stable loop does not accumulate them beyond its gain of a few dozen steps:
/// 10⁻¹⁵ rad is six orders above that, and ten below the trail of a loop without −d̂, T_c·|d| ≈
/// 5·10⁻⁶ rad. That loop (the law given d̂ = 0) ends on its computed trail `−T_c·M̂·M⁻¹·d`, within
/// 10⁻⁹ of it: the check is not blind.
#[test]
fn a_constant_drift_leaves_no_trailing_error_without_noise() {
    let mut s = standard();
    s.sigma = 0.0;
    let mut law = Law::new(loose_bounds(&s)).unwrap();
    let trace = run(&s, &mut law, REST, SETTLE + 4800, 1, &|_| 1.0);
    assert!(commands(&trace).iter().all(|c| !bound(c)), "a bound held");
    for x in &trace[SETTLE..] {
        for i in 0..2 {
            assert!(
                x.deviation[i].abs() <= 1e-15,
                "t = {} s: e[{i}] = {:e} rad",
                x.t,
                x.deviation[i]
            );
        }
    }

    s.law_drift = false;
    let mut law = Law::new(loose_bounds(&s)).unwrap();
    let trace = run(&s, &mut law, REST, SETTLE + 4800, 1, &|_| 1.0);
    let trail = apply(
        &matmul(&s.response, &inverse(&s.truth)),
        s.drift.map(|d| -s.time_constant * d),
    );
    let last = trace.last().unwrap().deviation;
    for i in 0..2 {
        assert!(
            (last[i] - trail[i]).abs() <= 1e-9 * trail[i].abs(),
            "e[{i}] = {:e}, the trail {:e}",
            last[i],
            trail[i]
        );
    }
}

/// With the noise, the mean deviation over 1 000 s tends to 0 within the noise. The loop is
/// linear (no bound binds: checked), and at ω = 0 its transfer from the measure's noise to e is
/// −I (computed: [`noise_density`] at z = 1 gives σ² per axis): the mean of e over N samples is
/// the mean of −n, filtered, of variance `S(0)/N`. Accepted within 4.5 of its standard deviations
/// (a false failure of probability 7·10⁻⁶ per axis); that tolerance, 0.015″, is 1/40 of the
/// trail without −d̂ (T_c·|d| ≥ 0.6″), and checked below a tenth of it.
#[test]
fn a_constant_drift_leaves_no_trailing_error_within_the_noise() {
    let s = standard();
    let mut law = Law::new(loose_bounds(&s)).unwrap();
    let n = 8000;
    let trace = run(&s, &mut law, REST, SETTLE + n, 2, &|_| 1.0);
    assert!(commands(&trace).iter().all(|c| !bound(c)), "a bound held");
    let density = noise_density(&s, C::ONE, Some(0));
    for i in 0..2 {
        let mean = trace[SETTLE..].iter().map(|x| x.deviation[i]).sum::<f64>() / n as f64;
        let tolerance = 4.5 * (density[i] / n as f64).sqrt();
        assert!(
            tolerance < s.time_constant * s.drift[i].abs() / 10.0,
            "the tolerance is not below the trail"
        );
        assert!(
            mean.abs() <= tolerance,
            "the mean of e[{i}] is {}″, the tolerance {}″",
            mean / ARCSEC,
            tolerance / ARCSEC
        );
    }
}

/// With a dead zone of 2″, without noise, |e| ends within its half-width and stays there: d̂
/// cancels the drift, the feedback is null inside, and outside it brings ê back to the edge. The
/// tolerance is the rounding's, 10⁻¹⁵ rad (as above), over an hour.
#[test]
fn with_a_dead_zone_the_deviation_stays_within_its_half_width_without_noise() {
    let mut s = standard();
    s.sigma = 0.0;
    s.dead_zone = 2.0 * ARCSEC;
    let mut law = Law::new(loose_bounds(&s)).unwrap();
    let trace = run(&s, &mut law, REST, SETTLE + 28_800, 3, &|_| 1.0);
    let worst = trace[SETTLE..]
        .iter()
        .map(|x| norm(x.deviation))
        .fold(0.0, f64::max);
    assert!(
        worst <= s.dead_zone / 2.0 + 1e-15,
        "|e| reached {}″",
        worst / ARCSEC
    );
}

/// With a dead zone of 2″ and the noise, over an hour, |e| stays within the half-width plus the
/// noise's tolerance, and does not grow. The calculation: the radial dead zone is
/// `DZ(ê) = ê − o`, o the projection of ê on the zone's disc, `|o| ≤ w/2`. The loop with the zone
/// is therefore the linear loop (the same noise, no bound binding: checked) with o as an offset
/// of the law's deviation, and since the loop is linear its deviation is the linear loop's plus
/// the response to o: per axis, `|e_i| ≤ |e_lin,i| + Σ_j ‖g_ij‖₁·w/2`, where `‖g_ij‖₁` is the ℓ1
/// norm of the impulse response from o_j to e_i ([`offset_gain`]: about 1, the loop following its
/// offset, a little more with M ≠ M̂). e_lin is Gaussian of the computed σ_e,i: accepted within
/// 6σ_e,i, beyond it with a probability of 2·10⁻⁹ per sample, 10⁻⁴ over the hour's 28 800 samples
/// and two axes. The bound must hold over the hour, and over its first and its last quarter.
/// (A zone that also cut −d̂ would not trail here: out of the zone the whole law acts again, and
/// e chatters on the edge. `dead_zone` is the test that catches it.)
#[test]
fn with_a_dead_zone_the_deviation_stays_within_its_half_width_plus_the_noise() {
    let mut s = standard();
    s.dead_zone = 2.0 * ARCSEC;
    let linear = {
        let mut l = s.clone();
        l.dead_zone = 0.0;
        l
    };
    let sigma = variances(&linear)[0];
    let gain = offset_gain(&linear);
    let tolerance: [f64; 2] =
        std::array::from_fn(|i| (gain[i][0] + gain[i][1]) * s.dead_zone / 2.0 + 6.0 * sigma[i]);
    let mut law = Law::new(loose_bounds(&s)).unwrap();
    let hour = 28_800;
    let trace = run(&s, &mut law, REST, SETTLE + hour, 4, &|_| 1.0);
    let issued = commands(&trace);
    assert!(issued.iter().all(|c| !bound(c)), "a bound held");
    assert!(
        issued.iter().any(|c| c.dead_zone),
        "the dead zone never acted"
    );
    let window = &trace[SETTLE..];
    for (name, part) in [
        ("the hour", window),
        ("its first quarter", &window[..hour / 4]),
        ("its last quarter", &window[3 * hour / 4..]),
    ] {
        for i in 0..2 {
            let worst = part
                .iter()
                .map(|x| x.deviation[i].abs())
                .fold(0.0, f64::max);
            assert!(
                worst <= tolerance[i],
                "{name}: |e[{i}]| reached {}″, the tolerance {}″",
                worst / ARCSEC,
                tolerance[i] / ARCSEC
            );
        }
    }
}
