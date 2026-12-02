// SOURCE: cyclops — 4_Firmware/register/src/matching.rs, the match through the prediction
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The match: geometric only, one to one, through the prediction.
//!
//! 1. Each reference star j is predicted at `p̂ⱼ = Â·Xⱼ + t̂`, with the covariance
//!    `Pⱼ = Â·Cⱼ·Âᵀ + Jⱼ·Σ_T·Jⱼᵀ` (its centroid's, carried by Â, and the prediction's at Xⱼ).
//! 2. A frame star i is within the gate of j when `d² = (xᵢ − p̂ⱼ)ᵀ·(Cᵢ + Pⱼ)⁻¹·(xᵢ − p̂ⱼ) ≤ GATE`.
//!    With a hint, only the hinted j is tried; without, the j of least d² (ties: the least j).
//!    The candidates are found through the references sorted by predicted x, within
//!    `|Δx| ≤ √(GATE·(max_j tr Pⱼ + tr Cᵢ))`, and a pair with `|Δ|² > GATE·tr(Cᵢ + Pⱼ)` is
//!    skipped before its d² (`d² ≥ |Δ|²/λ_max ≥ |Δ|²/tr`): a bound, never a different answer.
//! 3. One to one: a reference star aimed at by several frame stars goes to the one of least d²
//!    (ties: the least frame index); the others are rejected, the winner named. A loser does not
//!    try its next reference.
//!
//! The weight of a pair in the fit is `(Cᵢ + Â·Cⱼ·Âᵀ)⁻¹`: the prediction's covariance gates, it
//! does not weigh. A pair whose gate or weight matrix is not positive definite in f64 (impossible
//! in the reals: Cᵢ is) is outside the gate.

use crate::fit::Pair;
use crate::linalg::{ZERO2, add2, image_covariance, inverse2, mahalanobis2, sandwich2};
use crate::{Covariance2, GATE, Input, Mass, Point, Rejection, Status};

/// A reference star, predicted in the frame.
#[derive(Clone, Copy, Debug)]
pub struct Predicted {
    position: Point,
    /// `Â·Cⱼ·Âᵀ`, in pixels².
    carried: Covariance2,
    /// `Â·Cⱼ·Âᵀ + Jⱼ·Σ_T·Jⱼᵀ`, in pixels².
    gate: Covariance2,
}

impl Default for Predicted {
    fn default() -> Self {
        Predicted {
            position: [0.0; 2],
            carried: ZERO2,
            gate: ZERO2,
        }
    }
}

pub struct Matched {
    pub matched: usize,
    pub mass: Mass,
}

fn trace(c: &Covariance2) -> f64 {
    let t = c.xx + c.yy;
    if t.is_nan() { f64::INFINITY } else { t }
}

pub fn run(
    input: &Input<'_>,
    refs: &mut [Predicted],
    order: &mut [usize],
    claims: &mut [Option<(usize, f64)>],
    pairs: &mut [Pair],
    stars: &mut [Status],
) -> Matched {
    let a = &input.prediction.transform.linear;
    let t = &input.prediction.transform.translation;
    let sigma = &input.prediction.covariance;

    let mut max_trace: f64 = 0.0;
    for (j, (p, s)) in refs.iter_mut().zip(input.reference).enumerate() {
        let x = s.position;
        p.position = [
            a[0][0] * x[0] + a[0][1] * x[1] + t[0],
            a[1][0] * x[0] + a[1][1] * x[1] + t[1],
        ];
        p.carried = sandwich2(a, &s.covariance);
        p.gate = add2(&p.carried, &image_covariance(x, sigma));
        max_trace = max_trace.max(trace(&p.gate));
        order[j] = j;
        claims[j] = None;
    }
    order.sort_unstable_by(|&i, &j| {
        refs[i].position[0]
            .total_cmp(&refs[j].position[0])
            .then(i.cmp(&j))
    });

    // Pass 1: each frame star's candidate.
    for (i, f) in input.frame.iter().enumerate() {
        pairs[i] = Pair::default();
        let x = f.star.position;
        let c = &f.star.covariance;
        let d2_to = |j: usize| {
            let p = &refs[j];
            mahalanobis2(
                [x[0] - p.position[0], x[1] - p.position[1]],
                &add2(c, &p.gate),
            )
        };
        let candidate = match f.expected {
            Some(j) => {
                let d2 = d2_to(j);
                if d2 <= GATE {
                    Some((j, d2))
                } else {
                    stars[i] = Status::Rejected(Rejection::OutsideGate { reference: j, d2 });
                    None
                }
            }
            None => {
                let r2 = GATE * (max_trace + trace(c));
                let r = if r2.is_finite() {
                    r2.sqrt()
                } else {
                    f64::INFINITY
                };
                let lo = order.partition_point(|&j| refs[j].position[0] < x[0] - r);
                let mut best: Option<(usize, f64)> = None;
                for &j in &order[lo..] {
                    let p = &refs[j];
                    if !(p.position[0] <= x[0] + r) {
                        break;
                    }
                    let (dx, dy) = (x[0] - p.position[0], x[1] - p.position[1]);
                    if dx * dx + dy * dy > GATE * trace(&add2(c, &p.gate)) {
                        continue;
                    }
                    let d2 = d2_to(j);
                    if d2 <= GATE && best.is_none_or(|(bj, bd2)| d2 < bd2 || (d2 == bd2 && j < bj))
                    {
                        best = Some((j, d2));
                    }
                }
                if best.is_none() {
                    stars[i] = Status::Rejected(Rejection::NoReferenceInGate);
                }
                best
            }
        };
        let Some((j, d2)) = candidate else {
            continue;
        };
        let Some(w) = inverse2(&add2(c, &refs[j].carried)) else {
            stars[i] = Status::Rejected(match f.expected {
                Some(_) => Rejection::OutsideGate {
                    reference: j,
                    d2: f64::INFINITY,
                },
                None => Rejection::NoReferenceInGate,
            });
            continue;
        };
        pairs[i] = Pair {
            candidate: true,
            matched: false,
            reference: j,
            d2,
            x,
            big_x: input.reference[j].position,
            big_c: input.reference[j].covariance,
            w,
        };
    }

    // Pass 2: each reference star to its nearest claimant.
    for (i, p) in pairs.iter().enumerate() {
        if !p.candidate {
            continue;
        }
        let claim = &mut claims[p.reference];
        if claim.is_none_or(|(_, d2)| p.d2 < d2) {
            *claim = Some((i, p.d2));
        }
    }

    // Pass 3: the winners matched, the losers rejected; the mass over the matched pairs.
    let (mut matched, mut f_sum, mut g_sum, mut f_var, mut g_var) = (0, 0.0, 0.0, 0.0, 0.0);
    for (i, p) in pairs.iter_mut().enumerate() {
        if !p.candidate {
            continue;
        }
        let Some((winner, _)) = claims[p.reference] else {
            continue;
        };
        if winner != i {
            stars[i] = Status::Rejected(Rejection::LostToNearer {
                reference: p.reference,
                winner,
                d2: p.d2,
            });
            continue;
        }
        p.matched = true;
        matched += 1;
        let (f, g) = (&input.frame[i].star, &input.reference[p.reference]);
        f_sum += f.flux;
        g_sum += g.flux;
        f_var += f.flux_sigma * f.flux_sigma;
        g_var += g.flux_sigma * g.flux_sigma;
    }

    let mass = if g_sum > 0.0 {
        let ratio = f_sum / g_sum;
        Mass::Ratio {
            ratio,
            sigma: (f_var + ratio * ratio * g_var).sqrt() / g_sum,
        }
    } else {
        Mass::Undefined {
            reference_sum: g_sum,
        }
    };
    Matched { matched, mass }
}
