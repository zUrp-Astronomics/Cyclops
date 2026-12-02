// SOURCE: cyclops — 4_Firmware/actuator/src/residual.rs, the tests of the residual's structure
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Whether the steps leave in the residual of the fit a dynamic the model does not contain — a
//! resonance, a stick-slip at the start of motion — by the test of **the response to the steps**:
//! each measurement among the [`LAGS`] that follow the latest step, of either column, falls in the
//! bin (that step's column, its rank after it); a bin sums Δ·r, Δ the step and r the raw residual,
//! whose covariance under the model is Σ Δ²R. Each measurement is in one bin at most, so the bins
//! are independent and Σ sᵀ(ΣΔ²R)⁻¹s is a χ² of two degrees per bin.
//!
//! It is computed on the fitted residual, which the fit has pulled towards the model: the test is
//! then conservative, its p leaning towards 1 (measured, `README.md`, « The residual »), the more
//! so the closer the structure is to what the parameters can absorb.
//!
//! The crate had two tests of whiteness beside it, Ljung-Box on each whitened component, removed by
//! #312: the projection of the 18 parameters fitted biases the residual's autocorrelations, and at
//! the length of a calibration they rejected 2.4 % of white residuals at 1 % (`README.md`).

use crate::model::Step;

/// The ranks after a step of the response's test. 20 measurements span 2 s at 10 Hz: the scale of
/// the spring and of a mechanical resonance of the order of a hertz.
pub(crate) const LAGS: usize = 20;

/// One residual, for the response's test: its date (s, from t₀), its raw value (rad) and its
/// covariance (rad²: ξξ, ξη, ηη).
pub(crate) struct Residual {
    pub t: f64,
    pub r: [f64; 2],
    pub cov: [f64; 3],
}

/// The statistic of the response's test and its degrees, over the steps of the two columns
/// (each in increasing time) and the residuals (in increasing time).
pub(crate) fn step_response(steps: &[Vec<Step>; 2], residuals: &[Residual]) -> (f64, usize) {
    // Per bin: Σ Δ r (2) and Σ Δ² R (3).
    let mut sum = [[[0.0; 2]; LAGS]; 2];
    let mut var = [[[0.0; 3]; LAGS]; 2];
    let mut next = [0usize; 2];
    let mut latest: Option<(usize, f64)> = None; // (column, Δ)
    let mut latest_t = f64::NEG_INFINITY;
    let mut rank = 0usize;
    for res in residuals {
        // The latest step strictly before this measurement, of either column.
        for (j, column) in steps.iter().enumerate() {
            while let Some(step) = column.get(next[j]) {
                if step.t >= res.t {
                    break;
                }
                if step.t >= latest_t {
                    latest = Some((j, step.delta));
                    latest_t = step.t;
                    rank = 0;
                }
                next[j] += 1;
            }
        }
        let Some((j, delta)) = latest else { continue };
        if rank >= LAGS {
            continue;
        }
        for (s, r) in sum[j][rank].iter_mut().zip(res.r) {
            *s += delta * r;
        }
        for (v, c) in var[j][rank].iter_mut().zip(res.cov) {
            *v += delta * delta * c;
        }
        rank += 1;
    }
    let mut q = 0.0;
    let mut dof = 0;
    for j in 0..2 {
        for b in 0..LAGS {
            let [a, c, d] = var[j][b];
            let det = a * d - c * c;
            // An empty bin: no measurement at that rank after a step of that column.
            if det <= 0.0 {
                continue;
            }
            let [x, y] = sum[j][b];
            q += (d * x * x - 2.0 * c * x * y + a * y * y) / det;
            dof += 2;
        }
    }
    (q, dof)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tail::chi2_upper_even;

    /// A deterministic, decorrelated sequence (a linear congruential generator, centred, of
    /// variance 1/12): its autocorrelations are those of noise.
    fn noise(n: usize) -> Vec<f64> {
        let mut s: u64 = 0x2545_f491_4f6c_dd1d;
        (0..n)
            .map(|_| {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (s >> 11) as f64 / (1u64 << 53) as f64 - 0.5
            })
            .collect()
    }

    #[test]
    fn the_response_to_the_steps_sees_what_follows_them() {
        // Ten steps of each column, of alternating signs, every 50 samples; uniform noise of
        // variance 1/12 on each component.
        let n = 1000;
        let e = noise(2 * n);
        let mut steps: [Vec<Step>; 2] = [Vec::new(), Vec::new()];
        for k in 0..20 {
            let delta = if k % 2 == 0 { 2.0 } else { -2.0 };
            steps[k % 2].push(Step {
                t: 50.0 * k as f64 + 0.5,
                delta,
                dir: k % 2,
            });
        }
        let residual = |extra: &dyn Fn(usize) -> [f64; 2]| -> Vec<Residual> {
            (0..n)
                .map(|i| {
                    let x = extra(i);
                    Residual {
                        t: i as f64,
                        r: [e[2 * i] + x[0], e[2 * i + 1] + x[1]],
                        cov: [1.0 / 12.0, 0.0, 1.0 / 12.0],
                    }
                })
                .collect()
        };
        let (q, dof) = step_response(&steps, &residual(&|_| [0.0, 0.0]));
        assert_eq!(dof, 2 * 2 * LAGS);
        assert!(chi2_upper_even(q, dof) > 0.001, "Q = {q}");
        // Each step followed, on ξ, by a ringing of its sign, 0.5 for a noise of σ 0.29, over its
        // ten next samples: per column, a bin of rank x sums 10·2·0.5·sin x against a variance of
        // 10/3, 300 above the 80 degrees over the 20 bins with a signal, where the χ² of 80
        // degrees has a σ of 13 and its noncentral one of 40.
        let ring = |i: usize| {
            let k = i / 50;
            let x = i % 50;
            let sign = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            let v = if (1..=10).contains(&x) {
                sign * 0.5 * (x as f64).sin()
            } else {
                0.0
            };
            [v, 0.0]
        };
        let (q, dof) = step_response(&steps, &residual(&ring));
        assert!(chi2_upper_even(q, dof) < 1e-6, "Q = {q}");
    }
}
