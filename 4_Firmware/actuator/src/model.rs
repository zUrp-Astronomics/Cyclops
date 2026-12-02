// SOURCE: cyclops — 4_Firmware/actuator/src/model.rs, the response of one column to its steps
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The integrated effective command of one column of M, and its derivatives, at increasing
//! instants, in time linear in the number of steps plus the number of instants.
//!
//! Column j receives the command u_j(t), piecewise constant; the command in force at the first
//! instant t₀ is taken as established (the spring at rest). A step Δ at t_k reaches the axis after
//! the delay L_j, and from then on its share of the velocity is Δ·s(x), x = t − t_k − L_j,
//! s(x) = 1 − κ e^(−x/τ), with (κ, τ) those of the step's direction. The position needs the
//! integral, W_j(t) = u_j(t₀)·(t − t₀) + Σ_k Δ_k S(x_k), with S(x) = x − κτ(1 − e^(−x/τ)) for
//! x ≥ 0 and 0 before. Writing, over the steps already active, D = ΣΔ, A = ΣΔ·a (a = t_k + L),
//! and per direction Dσ = ΣΔ, Zσ = ΣΔ e^(−x/τσ), Yσ = ΣΔ x e^(−x/τσ):
//!
//! - W = u₀ t + (D t − A) − Σσ κσ Bσ, with Bσ = τσ (Dσ − Zσ);
//! - ∂W/∂L = −(D − Σσ κσ Zσ);
//! - ∂W/∂κσ = −Bσ;
//! - ∂W/∂ln τσ = −κσ (Bσ − Yσ).
//!
//! Z and Y follow exactly from one instant to the next, h later: Y ← e^(−h/τ)(Y + h Z),
//! Z ← e^(−h/τ) Z. Every time is relative to t₀.

/// A change of the command of one column: at `t` (s, from t₀), by `delta` (rad/s), rising
/// (`dir` 0) or falling (`dir` 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub t: f64,
    pub delta: f64,
    pub dir: usize,
}

/// What [`March::at`] returns for one instant: the integrated effective command `w` (rad) and its
/// derivatives; and the two pieces of the relaxed linear model of the initialisation, `w_lin`, the
/// integral without the spring, and `b`, the spring's share per direction before its κ.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ColumnValues {
    pub w: f64,
    pub dw_dl: f64,
    pub dw_dkappa: [f64; 2],
    pub dw_dlntau: [f64; 2],
    pub w_lin: f64,
    pub b: [f64; 2],
}

/// The state of one column marching through increasing instants.
pub(crate) struct March<'a> {
    steps: &'a [Step],
    u0: f64,
    delay: f64,
    kappa: [f64; 2],
    tau: [f64; 2],
    next: usize,
    now: f64,
    d_all: f64,
    a_all: f64,
    d: [f64; 2],
    z: [f64; 2],
    y: [f64; 2],
}

impl<'a> March<'a> {
    /// `tau` must be positive (the domain of the search guarantees it).
    pub fn new(steps: &'a [Step], u0: f64, delay: f64, kappa: [f64; 2], tau: [f64; 2]) -> Self {
        March {
            steps,
            u0,
            delay,
            kappa,
            tau,
            next: 0,
            now: 0.0,
            d_all: 0.0,
            a_all: 0.0,
            d: [0.0; 2],
            z: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn propagate(&mut self, to: f64) {
        let h = to - self.now;
        if h > 0.0 {
            for s in 0..2 {
                let f = (-h / self.tau[s]).exp();
                self.y[s] = f * (self.y[s] + h * self.z[s]);
                self.z[s] *= f;
            }
            self.now = to;
        }
    }

    /// The values at `t` (s, from t₀), `t` not before the previous call's.
    pub fn at(&mut self, t: f64) -> ColumnValues {
        while let Some(step) = self.steps.get(self.next) {
            let a = step.t + self.delay;
            if a > t {
                break;
            }
            self.propagate(a);
            self.d_all += step.delta;
            self.a_all += step.delta * a;
            self.d[step.dir] += step.delta;
            self.z[step.dir] += step.delta;
            self.next += 1;
        }
        self.propagate(t);
        let w_lin = self.u0 * t + (self.d_all * t - self.a_all);
        let b = [
            self.tau[0] * (self.d[0] - self.z[0]),
            self.tau[1] * (self.d[1] - self.z[1]),
        ];
        ColumnValues {
            w: w_lin - self.kappa[0] * b[0] - self.kappa[1] * b[1],
            dw_dl: -(self.d_all - self.kappa[0] * self.z[0] - self.kappa[1] * self.z[1]),
            dw_dkappa: [-b[0], -b[1]],
            dw_dlntau: [
                -self.kappa[0] * (b[0] - self.y[0]),
                -self.kappa[1] * (b[1] - self.y[1]),
            ],
            w_lin,
            b,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The integral by its definition, step by step, and its derivatives by central differences.
    fn direct(steps: &[Step], u0: f64, l: f64, k: [f64; 2], tau: [f64; 2], t: f64) -> f64 {
        let mut w = u0 * t;
        for s in steps {
            let x = t - s.t - l;
            if x >= 0.0 {
                let (kk, tt) = (k[s.dir], tau[s.dir]);
                w += s.delta * (x - kk * tt * (1.0 - (-x / tt).exp()));
            }
        }
        w
    }

    #[test]
    fn the_march_is_the_direct_sum_and_its_derivatives() {
        let steps = [
            Step {
                t: 1.0,
                delta: 2.0,
                dir: 0,
            },
            Step {
                t: 3.5,
                delta: -3.0,
                dir: 1,
            },
            Step {
                t: 4.0,
                delta: 0.5,
                dir: 0,
            },
            Step {
                t: 7.25,
                delta: -1.0,
                dir: 1,
            },
        ];
        let (u0, l, k, tau) = (0.3, 0.4, [0.3, 0.15], [1.1, 2.3]);
        let times: Vec<f64> = (0..120).map(|i| 0.0731 * i as f64).collect();
        let mut m = March::new(&steps, u0, l, k, tau);
        let e = 1e-6;
        for &t in &times {
            let v = m.at(t);
            let w = direct(&steps, u0, l, k, tau, t);
            assert!((v.w - w).abs() < 1e-12 * (1.0 + w.abs()), "w at {t}");
            // Away from a kink of S (an activation within e of t), the derivatives are smooth.
            if steps.iter().all(|s| (t - s.t - l).abs() > 10.0 * e) {
                let dl = (direct(&steps, u0, l + e, k, tau, t)
                    - direct(&steps, u0, l - e, k, tau, t))
                    / (2.0 * e);
                assert!((v.dw_dl - dl).abs() < 1e-6, "dL at {t}: {} {}", v.dw_dl, dl);
            }
            for s in 0..2 {
                let mut kp = k;
                let mut km = k;
                kp[s] += e;
                km[s] -= e;
                let dk = (direct(&steps, u0, l, kp, tau, t) - direct(&steps, u0, l, km, tau, t))
                    / (2.0 * e);
                assert!((v.dw_dkappa[s] - dk).abs() < 1e-6, "dκ at {t}");
                let mut tp = tau;
                let mut tm = tau;
                tp[s] *= e.exp();
                tm[s] *= (-e).exp();
                let dt =
                    (direct(&steps, u0, l, k, tp, t) - direct(&steps, u0, l, k, tm, t)) / (2.0 * e);
                assert!((v.dw_dlntau[s] - dt).abs() < 1e-6, "dlnτ at {t}");
                let mut k0 = k;
                k0[s] = 0.0;
                let b = (direct(&steps, u0, l, k0, tau, t) - w) / k[s];
                assert!((v.b[s] - b).abs() < 1e-9, "b at {t}");
            }
            let wl = direct(&steps, u0, l, [0.0, 0.0], tau, t);
            assert!((v.w_lin - wl).abs() < 1e-12 * (1.0 + wl.abs()));
        }
    }
}
