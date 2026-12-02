// SOURCE: cyclops — 4_Firmware/stats/src/chi2.rs, the χ² distribution
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The χ² distribution with k degrees of freedom, k from 1 to [`MAX_DOF`].
//!
//! Its distribution function is the regularized incomplete gamma function at `a = k/2`, `y = x/2`:
//! `P(k/2, x/2)`, and its survival function `Q = 1 − P`. Each is computed directly on its own
//! side, so that a small tail keeps its relative precision:
//! - for `y < a + 1`, the series `P = D·Σ yⁿ/((a+1)…(a+n))`, all its terms positive;
//! - else Legendre's continued fraction for `Q = D·a·CF`, evaluated by the modified Lentz
//!   algorithm (Numerical Recipes, 3rd ed., § 6.2, `gser` and `gcf`);
//!
//! where `D = yᵃe⁻ʸ/Γ(a+1)` is computed as a Poisson term, the way Loader does
//! (C. Loader, « Fast and accurate computation of binomial probabilities », 2000):
//! `D = exp(−stirlerr(a) − bd0(a, y)) / √(2πa)`, with `bd0(a, y) = a·ln(a/y) + y − a` by a series
//! when `a ≈ y`, so that the exponent of a term near the mode has no cancellation even at
//! a = 50 000. Since k is an integer, a is a half-integer, and for a < 15 `Γ(a+1)` is an exact
//! product (times `Γ(3/2) = √π/2`); from 15, Stirling's series to the term in a⁻⁹, whose remainder
//! is below the next term, `691/(360360·a¹¹)` < 3·10⁻¹⁷.
//!
//! The quantile is the root of the tail on the side of `p` (the lower one for `p ≤ 1/2`, else the
//! upper one at `1 − p`, exact in binary for `p ≥ 1/2`), by Newton's method on the density,
//! safeguarded by a bracket and bisection.
//!
//! The precision, measured against mpmath 1.3.0 at 90 digits (the reference table of the tests,
//! `tests/chi2_reference.txt`, and its generator `reference/chi2_reference.py`), is written on
//! [`ChiSquared`].

use crate::Error;
use std::f64::consts::TAU;

/// The most degrees of freedom the χ² is guaranteed for. The criterion's NIS over a window of
/// 3 000 samples of dimension 4 has 12 000; the bound leaves room for longer windows and the
/// tests prove it at 100 000.
pub const MAX_DOF: usize = 100_000;

/// The smallest probability a quantile is guaranteed for.
pub const PROBABILITY_MIN: f64 = 1e-12;

/// The largest probability a quantile is guaranteed for.
pub const PROBABILITY_MAX: f64 = 1.0 - 1e-12;

/// `ln √(2π)`.
const LN_SQRT_TAU: f64 = 0.918_938_533_204_672_8;

/// `Γ(3/2) = √π / 2`.
const GAMMA_THREE_HALVES: f64 = 0.886_226_925_452_758;

/// The bound of the series and of the continued fraction. A cost bound, never reached in the
/// domain: the series stops at the term where `Π y/(a+j) < ε/2`, which is below
/// `exp(−n(n−1)/(2(a+n)))` for `y < a+1`, and so is reached before n = 2 000 at a = 50 000 (1 761
/// in the sweep); the continued fraction converges in at most 357 steps over the reference table
/// and a sweep of 2 500 random points (README, « The χ² distribution: domain and precision »).
const MAX_TERMS: usize = 10_000;

/// The bound of the quantile's iterations: a cost bound, never reached (86 measured at most, at
/// k = 1 and p = 10⁻¹², where bisection walks down from k to 10⁻²⁴ before Newton takes over).
const MAX_ITERATIONS: usize = 1_000;

/// The χ² distribution with `dof` degrees of freedom, `1 ≤ dof ≤ MAX_DOF`.
///
/// **Guaranteed precision**, over the whole domain of `dof` and every finite `x ≥ 0`:
/// - [`cdf`](Self::cdf) and [`sf`](Self::sf): a relative error at most 10⁻¹² where the result is
///   at least 10⁻¹² (7·10⁻¹⁴ measured), at most 10⁻¹⁰ where it is at least 10⁻³⁰⁰ (3.3·10⁻¹²
///   measured, in a tail at 32 σ: the exponent of the term grows, and so does its rounding), an
///   absolute error at most 10⁻³⁰⁰ below;
/// - [`quantile`](Self::quantile), for `p` in `[PROBABILITY_MIN, PROBABILITY_MAX]`: a relative
///   error at most 10⁻¹² (3.2·10⁻¹⁵ measured).
///
/// A decision at a risk α therefore errs on α by a relative 10⁻¹² at most, far inside the 1 % the
/// criterion needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChiSquared {
    dof: usize,
}

impl ChiSquared {
    /// The χ² with `dof` degrees of freedom; refused outside `1..=MAX_DOF`.
    pub fn new(dof: usize) -> Result<Self, Error> {
        if (1..=MAX_DOF).contains(&dof) {
            Ok(Self { dof })
        } else {
            Err(Error::DegreesOfFreedomOutOfDomain { dof })
        }
    }

    /// Its degrees of freedom.
    pub fn dof(self) -> usize {
        self.dof
    }

    /// The distribution function, `Pr(X ≤ x)`. `x` is finite and non-negative.
    pub fn cdf(self, x: f64) -> Result<f64, Error> {
        Ok(self.tails(x)?.0)
    }

    /// The survival function, `Pr(X > x)`: the p-value of a statistic `x`, computed on its own
    /// side, not as `1 − cdf`. `x` is finite and non-negative.
    pub fn sf(self, x: f64) -> Result<f64, Error> {
        Ok(self.tails(x)?.1)
    }

    /// The quantile: the `x` where `cdf(x) = p`, for `p` in `[PROBABILITY_MIN, PROBABILITY_MAX]`.
    pub fn quantile(self, p: f64) -> Result<f64, Error> {
        if !(PROBABILITY_MIN..=PROBABILITY_MAX).contains(&p) {
            return Err(Error::ProbabilityOutOfDomain);
        }
        let a = self.half_dof();
        // The tail on the side of p, as an increasing function of x that is zero at the quantile.
        let lower = p <= 0.5;
        let target = if lower { p } else { 1.0 - p };
        let gap = |x: f64| {
            let (low, high) = regularized_gamma(a, x / 2.0);
            if lower { low - target } else { target - high }
        };

        // The bracket: the quantile is above 0, and below the first k·2ʲ where the gap is not
        // negative. Q(k/2, k·2ʲ⁻¹) < 10⁻¹² by j = 6 for k = 1 (the quantile at 1 − 10⁻¹² is 53) and
        // by j = 1 from k = 100: 64 doublings are never reached.
        let (mut low, mut high) = (0.0, self.dof as f64);
        for _ in 0..64 {
            if gap(high) >= 0.0 {
                break;
            }
            low = high;
            high *= 2.0;
        }

        let mut x = high;
        for _ in 0..MAX_ITERATIONS {
            let g = gap(x);
            if g == 0.0 {
                return Ok(x);
            }
            if g < 0.0 {
                low = x;
            } else {
                high = x;
            }
            let newton = x - g / density(a, x);
            // A Newton step out of the bracket (or a NaN, from a density that underflows) is
            // replaced by bisection.
            let next = if newton > low && newton < high {
                newton
            } else {
                0.5 * (low + high)
            };
            if (next - x).abs() <= 4.0 * f64::EPSILON * next
                || high - low <= 4.0 * f64::EPSILON * high
            {
                return Ok(next);
            }
            x = next;
        }
        Ok(x)
    }

    fn half_dof(self) -> f64 {
        self.dof as f64 / 2.0
    }

    /// `(cdf(x), sf(x))`.
    fn tails(self, x: f64) -> Result<(f64, f64), Error> {
        if !(x.is_finite() && x >= 0.0) {
            return Err(Error::ArgumentOutOfDomain);
        }
        Ok(regularized_gamma(self.half_dof(), x / 2.0))
    }
}

/// The χ² density at `x > 0` for `a = k/2`: `D(a, x/2)·a/x`.
fn density(a: f64, x: f64) -> f64 {
    poisson_term(a, x / 2.0) * a / x
}

/// `(P(a, y), Q(a, y))`, the regularized incomplete gamma functions, for a half-integer `a ≥ 1/2`
/// and a finite `y ≥ 0`.
fn regularized_gamma(a: f64, y: f64) -> (f64, f64) {
    if y == 0.0 {
        return (0.0, 1.0);
    }
    let d = poisson_term(a, y);
    if y < a + 1.0 {
        let p = d * lower_series(a, y);
        (p, 1.0 - p)
    } else {
        let q = d * a * upper_fraction(a, y);
        (1.0 - q, q)
    }
}

/// `Σ yⁿ/((a+1)…(a+n))`, n from 0, for `0 < y < a + 1`: every term is positive and smaller than
/// the one before.
fn lower_series(a: f64, y: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for n in 1..=MAX_TERMS {
        term *= y / (a + n as f64);
        sum += term;
        if term < 0.5 * f64::EPSILON * sum {
            break;
        }
    }
    sum
}

/// Legendre's continued fraction `1/(y+1−a− 1·(1−a)/(y+3−a− 2·(2−a)/(y+5−a− …)))`, for
/// `y ≥ a + 1`, by the modified Lentz algorithm (Numerical Recipes, 3rd ed., § 6.2, `gcf`).
fn upper_fraction(a: f64, y: f64) -> f64 {
    const TINY: f64 = 1e-300;
    let mut b = y + 1.0 - a;
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..=MAX_TERMS {
        let i = i as f64;
        let an = -i * (i - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < TINY {
            d = TINY;
        }
        c = b + an / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < f64::EPSILON {
            break;
        }
    }
    h
}

/// `yᵃe⁻ʸ/Γ(a+1)`, for a half-integer `a ≥ 1/2` and `y > 0`: a Poisson term,
/// `exp(−stirlerr(a) − bd0(a, y)) / √(2πa)`.
fn poisson_term(a: f64, y: f64) -> f64 {
    (-stirling_error(a) - deviance(a, y)).exp() / (TAU * a).sqrt()
}

/// `ln Γ(a+1) − (a + 1/2)·ln a + a − ln √(2π)`, the error of Stirling's formula, for a
/// half-integer `a ≥ 1/2`.
fn stirling_error(a: f64) -> f64 {
    if a < 15.0 {
        // Γ(a+1) = a·(a−1)·…·2, or a·(a−1)·…·(3/2)·Γ(3/2): at most 15 exact factors.
        let (mut gamma, mut z) = (1.0, a);
        while z > 1.0 {
            gamma *= z;
            z -= 1.0;
        }
        if z == 0.5 {
            gamma *= GAMMA_THREE_HALVES;
        }
        gamma.ln() - (a + 0.5) * a.ln() + a - LN_SQRT_TAU
    } else {
        // Σ B₂ⱼ/(2j(2j−1)·a²ʲ⁻¹), j = 1 to 5.
        let a2 = a * a;
        (1.0 / 12.0
            - (1.0 / 360.0 - (1.0 / 1260.0 - (1.0 / 1680.0 - (1.0 / 1188.0) / a2) / a2) / a2) / a2)
            / a
    }
}

/// `a·ln(a/y) + y − a`, the deviance of a Poisson term, without cancellation near `y = a`
/// (Loader's `bd0`): there, with `v = (a−y)/(a+y)`, it is `(a−y)·v + 2a·Σ v²ʲ⁺¹/(2j+1)`, j from 1,
/// whose terms fall by `v² < 1/100` each.
fn deviance(a: f64, y: f64) -> f64 {
    if (a - y).abs() < 0.1 * (a + y) {
        let v = (a - y) / (a + y);
        let v2 = v * v;
        let mut sum = (a - y) * v;
        let mut power = 2.0 * a * v;
        for j in 1..100_u32 {
            power *= v2;
            let next = sum + power / f64::from(2 * j + 1);
            if next == sum {
                break;
            }
            sum = next;
        }
        sum
    } else {
        // a/y overflows only for a subnormal y; ln a − ln y then loses nothing that matters.
        let ratio = a / y;
        let log_ratio = if ratio.is_finite() {
            ratio.ln()
        } else {
            a.ln() - y.ln()
        };
        a * log_ratio + y - a
    }
}
