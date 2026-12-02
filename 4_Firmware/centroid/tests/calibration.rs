// SOURCE: cyclops — 4_Firmware/centroid/tests/calibration.rs, the uncertainty tells the truth over the domain
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: bounds fixed in advance by the calculation (δ, k, N), the variance on
// every star drawn, the false neighbours bounded apart; `LIMITS` and the flag `uncalibrated` gone

//! **The covariance tells the truth over the required domain — 1.6 to 5 px of true FWHM, SNR 30
//! to 500 —** on the model's family (the Gaussian) and on two profiles it does not suppose (Moffat
//! β = 2.5 and β = 4): the whitened position errors `L⁻¹·(x̂ − x)` have the variance 1, within the
//! margin of model bias δ and the sampling tolerance s, both fixed here before any measure.
//!
//! **The cells**: the three families × FWHM 1.6, 2.5 and 5 px × SNR 30, 100 and 500 — 27 cells, the
//! corners and the middle of the domain. Each draws `STARS` stars, each centred uniformly within
//! half a pixel of its window's centre, with its own noise (`common`), in a window built for it:
//! inside, unsaturated, isolated.
//!
//! **Every star drawn counts.** Each gives two whitened errors, x and y: N = 2·`STARS` per cell,
//! always. A star flagged `neighbour` keeps its returned position and counts: on an isolated star
//! that flag is a false alarm of the neighbour test, which is bounded apart (below), not a reason
//! to take the star out. Any other flag — saturated, edge, faint, not converged — on a star of a
//! cell of the domain fails the test.
//!
//! **The bound of a cell**: the variance of its N whitened errors within `[1 − (δ + s), 1 + (δ + s)]`:
//! - δ = 0.10, the margin of model bias admitted on the variance (the architect's decision 2, a
//!   decision of product taken before any measure): a σ announced too small by 5 % at most;
//! - s = k·√(2/N), the sampling tolerance: under N(0, v) the sample variance of N values has the
//!   standard deviation v·√(2/N).
//!
//! **k, from the number of checks** (`the_bounds_are_written_by_the_calculation` computes it): the
//! suite makes 63 checks — the position's variance in the 27 cells, the flux's in the 9 cells of
//! the model's family (`(F̂ − F)/σ_F`, one a star, N = `STARS`), and the count of false
//! neighbours in the 27 cells. Its false alarm, the probability that a crate whose variance is
//! within `[1 − δ, 1 + δ]` fails one check by chance, is held at α = 10⁻³ by Bonferroni: α/63 a
//! check. For a variance, two-sided, z = Φ⁻¹(1 − α/126) = 4.316; and since at the edge of the
//! margin, v = 1 + δ, the sample variance spreads (1 + δ) times wider, k = (1 + δ)·z = 4.748.
//! The χ² is skewed: its exact tail, by Wilson–Hilferty, at v = 1 + δ above and v = 1 − δ below,
//! is 1.03·10⁻⁵ for the position and 1.14·10⁻⁵ for the flux, under α/63 = 1.59·10⁻⁵ (asserted).
//!
//! **N, fixed in advance, the same for every cell**: s ≤ 0.05 needs N ≥ 2·(k/0.05)² = 18 034, so
//! 9 017 stars; `STARS` = 10 000, N = 20 000, s = 0.0475. (The flux, one error a star: s = 0.067.)
//!
//! **The false neighbours, bounded apart, by the calculation.** The test of light rising outwards
//! (`src/neighbour.rs`) makes `8·(R − 3)·(R − 2)/2` comparisons at 5 σ for the R rings of a window
//! (`R = ⌈√2·(side − 2)⌉ + 1`), each a false alarm with the probability Q(5) = 2.87·10⁻⁷ under
//! Gaussian noise: by the union bound, which ignores their correlation and only overstates, the
//! rate p of a star is their product — 1.5·10⁻⁴ for the 11 × 11 window of a Gaussian of 1.6 px,
//! 1.6·10⁻³ for the 29 × 29 of a Moffat of 5 px. The count of a cell is at most the smallest b
//! with `P(Binomial(STARS, p) > b) ≤ α/63`. (The other path to the flag, more than half of the
//! frame clipped from the background at 3 σ, is under 10⁻²⁰ for an isolated star: not counted.)
//!
//! **The mean** of the whitened errors is measured and written (the test prints it), without a
//! bound: the phase bias bounds it (`tests/phase_bias.rs`). So is the excess kurtosis, which the
//! tolerance's √(2/N) supposes near 0.
//!
//! **These bounds can fail**: a cell outside its bound, or one of its stars with a flag other than
//! `neighbour`, fails the suite. Nothing here is taken from a measure of this crate.

mod common;

use common::*;
use std::time::Instant;

/// The suite's false alarm.
const ALPHA: f64 = 1e-3;
/// The margin of model bias on the variance.
const DELTA: f64 = 0.10;
/// The stars of a cell, fixed in advance (above), the same for every cell.
const STARS: usize = 10_000;
/// The cells: the position's variance in each, the flux's in those of the model's family, and the
/// false neighbours in each.
const CELLS: usize = 27;
const FLUX_CELLS: usize = 9;
const CHECKS: usize = CELLS + FLUX_CELLS + CELLS;
/// The neighbour test's significance and gap (`src/neighbour.rs`).
const NEIGHBOUR_SIGMAS: f64 = 5.0;
const NEIGHBOUR_SECTORS: usize = 8;
const NEIGHBOUR_GAP: usize = 3;

/// The standard normal density.
fn phi(x: f64) -> f64 {
    (-0.5 * x * x).exp() / std::f64::consts::TAU.sqrt()
}

/// Q(z) = P(Z > z), z ≥ 0, by composite Simpson on [z, z + 12] (the rest is under 10⁻³²), 6000
/// intervals: an error under 10⁻¹² of Q at z ≤ 6.
fn normal_tail(z: f64) -> f64 {
    let n = 6000;
    let h = 12.0 / n as f64;
    let mut s = phi(z) + phi(z + 12.0);
    for i in 1..n {
        s += if i % 2 == 1 { 4.0 } else { 2.0 } * phi(z + h * i as f64);
    }
    s * h / 3.0
}

/// z such that Q(z) = p, by bisection.
fn normal_quantile(p: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 10.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if normal_tail(mid) > p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// k = (1 + δ)·z, z the two-sided Bonferroni quantile of a check.
fn k() -> f64 {
    (1.0 + DELTA) * normal_quantile(ALPHA / CHECKS as f64 / 2.0)
}

/// s = k·√(2/N).
fn tolerance(n: usize) -> f64 {
    k() * (2.0 / n as f64).sqrt()
}

/// P(S > x) for S = χ²_ν/ν, by Wilson–Hilferty: (S)^⅓ is normal of mean 1 − 2/(9ν) and variance
/// 2/(9ν).
fn chi2_mean_above(x: f64, nu: f64) -> f64 {
    let c = 2.0 / (9.0 * nu);
    normal_tail((x.cbrt() - (1.0 - c)) / c.sqrt())
}

/// The largest chance of a calibrated variance (within `[1 − δ, 1 + δ]`) failing its check of N
/// values: at v = 1 + δ above the band, at v = 1 − δ below it (the sample variance has ν = N − 1).
fn false_alarm(n: usize) -> f64 {
    let s = tolerance(n);
    let nu = (n - 1) as f64;
    let above = chi2_mean_above((1.0 + DELTA + s) / (1.0 + DELTA), nu);
    let below = 1.0 - chi2_mean_above((1.0 - DELTA - s) / (1.0 - DELTA), nu);
    above.max(below)
}

/// The rings of a window (`src/neighbour.rs`): from its centre to the farthest corner of its
/// inside, plus one.
fn rings(side: usize) -> usize {
    let n = (side - 2) as f64;
    (n * n + n * n).sqrt().ceil() as usize + 1
}

/// The neighbour test's false alarm on an isolated star, by the union bound.
fn neighbour_rate(side: usize) -> f64 {
    let r = rings(side);
    let comparisons = NEIGHBOUR_SECTORS * (r - NEIGHBOUR_GAP) * (r - NEIGHBOUR_GAP + 1) / 2;
    comparisons as f64 * normal_tail(NEIGHBOUR_SIGMAS)
}

/// The smallest b with P(Binomial(n, p) > b) ≤ `ALPHA`/`CHECKS`.
fn neighbour_bound(n: usize, p: f64) -> usize {
    let budget = ALPHA / CHECKS as f64;
    let mut pmf = (1.0 - p).powi(n as i32);
    let mut cdf = pmf;
    let mut b = 0;
    while 1.0 - cdf > budget {
        pmf *= (n - b) as f64 / (b + 1) as f64 * p / (1.0 - p);
        b += 1;
        cdf += pmf;
    }
    b
}

fn check_cell(profile: Profile, fwhm: f64, snr: f64, seed: u64) {
    let start = Instant::now();
    let c = calibration(profile, fwhm, snr, STARS, seed);
    let seconds = start.elapsed().as_secs_f64();
    let what = format!("{} {fwhm} px SNR {snr}", profile.name());
    let side = side(fwhm, profile);
    let rate = neighbour_rate(side);
    let bound = neighbour_bound(STARS, rate);
    let n = 2 * c.drawn;
    let s = tolerance(n);
    let (lo, hi) = (1.0 - (DELTA + s), 1.0 + (DELTA + s));
    eprintln!(
        "{what}: N {n}, variance {:.4} in [{lo:.4}, {hi:.4}], mean {:+.4}, kurtosis {:+.3}; \
         flux variance {:.4}, mean {:+.4}, F̂/F {:.4}; fitted FWHM {:.3} ± {:.3} px; \
         neighbours {} (bound {bound}, rate {:.1e} measured, {rate:.1e} computed, {side} × {side}); \
         flags sat/edge/faint/nc {}/{}/{}/{}; {seconds:.1} s",
        c.variance,
        c.mean,
        c.kurtosis,
        c.flux_variance,
        c.flux_mean,
        c.flux_ratio,
        c.fwhm,
        c.fwhm_sd,
        c.flags[4],
        c.flags[4] as f64 / c.drawn as f64,
        c.flags[0],
        c.flags[1],
        c.flags[2],
        c.flags[3],
    );
    assert_eq!(
        c.flags[..4],
        [0; 4],
        "{what}: flags saturated/edge/faint/not converged on stars of the domain"
    );
    // Every star drawn counts: no flag but `neighbour` (asserted above).
    assert_eq!(c.measured, c.drawn, "{what}");
    assert!(
        c.flags[4] <= bound,
        "{what}: {} isolated stars flagged as neighbours, over {bound}",
        c.flags[4]
    );
    assert!(
        c.variance >= lo && c.variance <= hi,
        "{what}: variance {:.4} outside [{lo:.4}, {hi:.4}] (N {n}, k {:.3}, s {s:.4})",
        c.variance,
        k()
    );
    if profile == Profile::Gaussian {
        let sf = tolerance(c.drawn);
        let (lo, hi) = (1.0 - (DELTA + sf), 1.0 + (DELTA + sf));
        assert!(
            c.flux_variance >= lo && c.flux_variance <= hi,
            "{what}: flux variance {:.4} outside [{lo:.4}, {hi:.4}]",
            c.flux_variance
        );
    }
}

/// The calculation of the bounds, written and checked: s ≤ 0.05; the χ²'s own tail within the
/// budget of a check; and the computed rates of the neighbour test, against the table's values.
#[test]
fn the_bounds_are_written_by_the_calculation() {
    // Q against Abramowitz & Stegun, table 26.1 (Q(3) = 1.349 898·10⁻³, Q(5) = 2.866 516·10⁻⁷).
    assert!((normal_tail(3.0) / 1.349_898e-3 - 1.0).abs() < 1e-6);
    assert!((normal_tail(5.0) / 2.866_516e-7 - 1.0).abs() < 1e-6);
    let z = normal_quantile(ALPHA / CHECKS as f64 / 2.0);
    let k = k();
    let s = tolerance(2 * STARS);
    eprintln!(
        "{CHECKS} checks, α {ALPHA}: z {z:.4}, k {k:.4}; N {} → s {s:.4}; flux N {STARS} → s {:.4}; \
         χ² tail {:.2e} (position), {:.2e} (flux), budget {:.2e}",
        2 * STARS,
        tolerance(STARS),
        false_alarm(2 * STARS),
        false_alarm(STARS),
        ALPHA / CHECKS as f64
    );
    assert_eq!(CELLS, 3 * 3 * 3);
    assert!((z - 4.316).abs() < 1e-3, "z {z}");
    assert!((k - 4.748).abs() < 1e-3, "k {k}");
    assert!(s <= 0.05, "s {s}: too few stars a cell");
    assert!(2.0 * (k / 0.05).powi(2) <= (2 * STARS) as f64);
    assert!(false_alarm(2 * STARS) <= ALPHA / CHECKS as f64);
    assert!(false_alarm(STARS) <= ALPHA / CHECKS as f64);
    // The rate of the largest window, 29 × 29: 1.6·10⁻³ a star (#277's).
    assert_eq!(side(5.0, Profile::Moffat(2.5)), 29);
    assert!((neighbour_rate(29) / 1.612e-3 - 1.0).abs() < 1e-3);
    for side in [11, 15, 19, 21, 29] {
        let p = neighbour_rate(side);
        eprintln!(
            "{side} × {side}: {} rings, p {p:.2e}, {:.1} expected, bound {}",
            rings(side),
            p * STARS as f64,
            neighbour_bound(STARS, p)
        );
    }
}

macro_rules! cells {
    ($($name:ident: $profile:expr, $fwhm:expr, $snr:expr, $seed:expr;)*) => {
        $(
            #[test]
            fn $name() {
                check_cell($profile, $fwhm, $snr, $seed);
            }
        )*
    };
}

cells! {
    gaussian_1_6_snr_30: Profile::Gaussian, 1.6, 30.0, 3100;
    gaussian_1_6_snr_100: Profile::Gaussian, 1.6, 100.0, 3101;
    gaussian_1_6_snr_500: Profile::Gaussian, 1.6, 500.0, 3102;
    gaussian_2_5_snr_30: Profile::Gaussian, 2.5, 30.0, 3110;
    gaussian_2_5_snr_100: Profile::Gaussian, 2.5, 100.0, 3111;
    gaussian_2_5_snr_500: Profile::Gaussian, 2.5, 500.0, 3112;
    gaussian_5_snr_30: Profile::Gaussian, 5.0, 30.0, 3120;
    gaussian_5_snr_100: Profile::Gaussian, 5.0, 100.0, 3121;
    gaussian_5_snr_500: Profile::Gaussian, 5.0, 500.0, 3122;
    moffat_2_5_1_6_snr_30: Profile::Moffat(2.5), 1.6, 30.0, 3200;
    moffat_2_5_1_6_snr_100: Profile::Moffat(2.5), 1.6, 100.0, 3201;
    moffat_2_5_1_6_snr_500: Profile::Moffat(2.5), 1.6, 500.0, 3202;
    moffat_2_5_2_5_snr_30: Profile::Moffat(2.5), 2.5, 30.0, 3210;
    moffat_2_5_2_5_snr_100: Profile::Moffat(2.5), 2.5, 100.0, 3211;
    moffat_2_5_2_5_snr_500: Profile::Moffat(2.5), 2.5, 500.0, 3212;
    moffat_2_5_5_snr_30: Profile::Moffat(2.5), 5.0, 30.0, 3220;
    moffat_2_5_5_snr_100: Profile::Moffat(2.5), 5.0, 100.0, 3221;
    moffat_2_5_5_snr_500: Profile::Moffat(2.5), 5.0, 500.0, 3222;
    moffat_4_1_6_snr_30: Profile::Moffat(4.0), 1.6, 30.0, 3300;
    moffat_4_1_6_snr_100: Profile::Moffat(4.0), 1.6, 100.0, 3301;
    moffat_4_1_6_snr_500: Profile::Moffat(4.0), 1.6, 500.0, 3302;
    moffat_4_2_5_snr_30: Profile::Moffat(4.0), 2.5, 30.0, 3310;
    moffat_4_2_5_snr_100: Profile::Moffat(4.0), 2.5, 100.0, 3311;
    moffat_4_2_5_snr_500: Profile::Moffat(4.0), 2.5, 500.0, 3312;
    moffat_4_5_snr_30: Profile::Moffat(4.0), 5.0, 30.0, 3320;
    moffat_4_5_snr_100: Profile::Moffat(4.0), 5.0, 100.0, 3321;
    moffat_4_5_snr_500: Profile::Moffat(4.0), 5.0, 500.0, 3322;
}
