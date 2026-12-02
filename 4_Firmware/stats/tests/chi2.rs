// SOURCE: cyclops — 4_Firmware/stats/tests/chi2.rs, the χ² distribution against its references
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The χ² distribution function, survival function and quantiles, checked against:
//! - mpmath 1.3.0 at 90 digits, over the whole domain: `chi2_reference.txt`, written by
//!   `reference/chi2_reference.py` (the command is in the script) — 20 degrees of freedom from 1 to
//!   100 000, 28 arguments each from 10⁻⁶·k to 20 standard deviations above k, and 12 × 15
//!   quantiles from p = 10⁻¹² to 1 − 10⁻¹²;
//! - the published table of NIST/SEMATECH, up to 100 degrees;
//! - the closed forms at 2 and 4 degrees.
//!
//! The tolerances are the guarantees written on `ChiSquared`, not the errors measured.

use cyclops_stats::{ChiSquared, Error, MAX_DOF, PROBABILITY_MAX, PROBABILITY_MIN};

const REFERENCE: &str = include_str!("chi2_reference.txt");

/// The guaranteed relative error of the distribution and survival functions where the value is at
/// least 10⁻¹², and where it is at least 10⁻³⁰⁰; below, the guaranteed absolute error.
const RELATIVE_DECISION: f64 = 1e-12;
const RELATIVE_TAIL: f64 = 1e-10;
const ABSOLUTE_UNDERFLOW: f64 = 1e-300;

/// The guaranteed relative error of a quantile.
const RELATIVE_QUANTILE: f64 = 1e-12;

fn chi2(dof: usize) -> ChiSquared {
    ChiSquared::new(dof).expect("a degree of freedom of the domain")
}

/// Checks a probability against its reference, at the guarantee of its range; returns its
/// relative error where one is guaranteed.
fn check_probability(what: &str, got: f64, reference: f64) -> f64 {
    if reference >= 1e-300 {
        let error = (got - reference).abs() / reference;
        let bound = if reference >= 1e-12 {
            RELATIVE_DECISION
        } else {
            RELATIVE_TAIL
        };
        assert!(
            error <= bound,
            "{what}: {got:e} against {reference:e}, relative error {error:e} > {bound:e}"
        );
        error
    } else {
        assert!(
            (got - reference).abs() <= ABSOLUTE_UNDERFLOW,
            "{what}: {got:e} against {reference:e}"
        );
        0.0
    }
}

fn fields(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

fn number(s: &str) -> f64 {
    s.parse().expect("a number of the reference")
}

#[test]
fn distribution_and_survival_match_mpmath_over_the_domain() {
    let (mut rows, mut worst) = (0, 0.0_f64);
    let mut dofs = Vec::new();
    for line in REFERENCE.lines().filter(|l| l.starts_with("cdf ")) {
        let f = fields(line);
        let dof: usize = f[1].parse().unwrap();
        let (x, p, q) = (number(f[2]), number(f[3]), number(f[4]));
        let d = chi2(dof);
        let what = format!("dof {dof}, x {x:e}");
        worst = worst.max(check_probability(
            &format!("cdf, {what}"),
            d.cdf(x).unwrap(),
            p,
        ));
        worst = worst.max(check_probability(
            &format!("sf, {what}"),
            d.sf(x).unwrap(),
            q,
        ));
        if !dofs.contains(&dof) {
            dofs.push(dof);
        }
        rows += 1;
    }
    println!("{rows} points, worst relative error {worst:e}");
    assert!(rows > 500, "the reference table is read: {rows} rows");
    for dof in [1, 10, 100, 1000, 20_000, MAX_DOF] {
        assert!(
            dofs.contains(&dof),
            "the table covers {dof} degrees of freedom"
        );
    }
}

#[test]
fn quantiles_match_mpmath_over_the_domain() {
    let (mut rows, mut worst) = (0, 0.0_f64);
    let mut dofs = Vec::new();
    for line in REFERENCE.lines().filter(|l| l.starts_with("quantile ")) {
        let f = fields(line);
        let dof: usize = f[1].parse().unwrap();
        let (p, x) = (number(f[2]), number(f[3]));
        let got = chi2(dof).quantile(p).unwrap();
        let error = (got - x).abs() / x;
        assert!(
            error <= RELATIVE_QUANTILE,
            "dof {dof}, p {p:e}: {got:e} against {x:e}, relative error {error:e}"
        );
        worst = worst.max(error);
        if !dofs.contains(&dof) {
            dofs.push(dof);
        }
        rows += 1;
    }
    println!("{rows} quantiles, worst relative error {worst:e}");
    assert!(rows >= 180, "the reference table is read: {rows} rows");
    for dof in [1, 10, 100, 1000, 20_000, MAX_DOF] {
        assert!(
            dofs.contains(&dof),
            "the table covers {dof} degrees of freedom"
        );
    }
}

/// NIST/SEMATECH e-Handbook of Statistical Methods, § 1.3.6.7.4, « Critical Values of the
/// Chi-Square Distribution » (https://www.itl.nist.gov/div898/handbook/eda/section3/eda3674.htm):
/// the upper-tail critical values at α = 0.10, 0.05, 0.025, 0.01, 0.001, and the lower-tail ones at
/// the same probabilities, to three decimals.
#[test]
fn quantiles_match_the_nist_table() {
    let alphas = [0.10, 0.05, 0.025, 0.01, 0.001];
    let table: [(usize, [f64; 5], [f64; 5]); 3] = [
        (
            1,
            [2.706, 3.841, 5.024, 6.635, 10.828],
            [0.016, 0.004, 0.001, 0.000, 0.000],
        ),
        (
            10,
            [15.987, 18.307, 20.483, 23.209, 29.588],
            [4.865, 3.940, 3.247, 2.558, 1.479],
        ),
        (
            100,
            [118.498, 124.342, 129.561, 135.807, 149.449],
            [82.358, 77.929, 74.222, 70.065, 61.918],
        ),
    ];
    for (dof, upper, lower) in table {
        for (i, alpha) in alphas.into_iter().enumerate() {
            let up = chi2(dof).quantile(1.0 - alpha).unwrap();
            let low = chi2(dof).quantile(alpha).unwrap();
            // Three decimals: half a unit of the last one.
            assert!(
                (up - upper[i]).abs() <= 5e-4,
                "dof {dof}, upper {alpha}: {up}"
            );
            assert!(
                (low - lower[i]).abs() <= 5e-4,
                "dof {dof}, lower {alpha}: {low}"
            );
        }
    }
}

/// χ²(2) is exponential: `sf(x) = e^(−x/2)`; χ²(4): `sf(x) = e^(−x/2)·(1 + x/2)`. The quantiles
/// follow: `−2·ln(1 − p)` at 2 degrees.
#[test]
fn closed_forms_at_two_and_four_degrees() {
    for x in [1e-3_f64, 0.5, 1.0, 2.0, 5.0, 20.0, 100.0, 600.0] {
        let two = (-x / 2.0).exp();
        let four = (-x / 2.0).exp() * (1.0 + x / 2.0);
        check_probability(&format!("sf(2), x {x}"), chi2(2).sf(x).unwrap(), two);
        check_probability(&format!("sf(4), x {x}"), chi2(4).sf(x).unwrap(), four);
    }
    for p in [1e-9_f64, 0.05, 0.5, 0.95, 0.999] {
        let exact = -2.0 * (-p).ln_1p();
        let got = chi2(2).quantile(p).unwrap();
        assert!(
            (got - exact).abs() <= RELATIVE_QUANTILE * exact,
            "p {p}: {got} against {exact}"
        );
    }
}

#[test]
fn the_tails_are_each_computed_on_their_own_side() {
    // Twenty standard deviations above the mean at 20 000 degrees: sf is of the order of 10⁻⁸⁰,
    // which 1 − cdf could not give.
    let d = chi2(20_000);
    let x = 20_000.0 + 20.0 * 200.0;
    let q = d.sf(x).unwrap();
    assert!(q > 0.0 && q < 1e-60, "sf {q:e}");
    assert_eq!(d.cdf(x).unwrap(), 1.0);
    assert_eq!(d.cdf(0.0).unwrap(), 0.0);
    assert_eq!(d.sf(0.0).unwrap(), 1.0);
}

#[test]
fn degrees_of_freedom_outside_the_domain_are_refused() {
    assert_eq!(
        ChiSquared::new(0),
        Err(Error::DegreesOfFreedomOutOfDomain { dof: 0 })
    );
    assert_eq!(
        ChiSquared::new(MAX_DOF + 1),
        Err(Error::DegreesOfFreedomOutOfDomain { dof: MAX_DOF + 1 })
    );
    assert_eq!(chi2(MAX_DOF).dof(), MAX_DOF);
}

#[test]
fn arguments_and_probabilities_outside_the_domain_are_refused() {
    let d = chi2(10);
    for x in [-1e-300, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(d.cdf(x), Err(Error::ArgumentOutOfDomain), "cdf({x})");
        assert_eq!(d.sf(x), Err(Error::ArgumentOutOfDomain), "sf({x})");
    }
    for p in [
        0.0,
        PROBABILITY_MIN / 2.0,
        1.0 - 1e-13,
        1.0,
        -0.5,
        2.0,
        f64::NAN,
    ] {
        assert_eq!(d.quantile(p), Err(Error::ProbabilityOutOfDomain), "p {p}");
    }
    assert!(d.quantile(PROBABILITY_MIN).is_ok());
    assert!(d.quantile(PROBABILITY_MAX).is_ok());
}
