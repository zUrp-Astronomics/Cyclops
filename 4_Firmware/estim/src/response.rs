// SOURCE: cyclops — 4_Firmware/estim/src/response.rs, the mount's response to the command
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The effective command of one column, w_j, from the commands sent: the pure delay, then the
//! spring of the step's direction (the convention `actuator` identifies, its README § The model).
//! A change Δ sent at t_s arrives at t_s + L_j and adds Δ·[(1 − κ) + κ(1 − e^(−x/τ))] from there:
//! Δ at once, minus a **deficit** κΔ that decays as e^(−x/τ). The deficits of all the steps of
//! one direction share (κ, τ), so they add up into one number per direction, and
//!
//!   w_j(t) = arrived_j(t) − deficit_rising_j(t) − deficit_falling_j(t).
//!
//! Everything here is deterministic: the response carries no noise, its parameters are given. It
//! is a known input of the filter, as the command it comes from.

use crate::Spring;

/// The response of one column, what decays: the command arrived and the two deficits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settle {
    /// The last command arrived at the axis, rad/s.
    pub arrived: f64,
    /// The deficits of the rising and the falling steps, rad/s.
    pub deficit: [f64; 2],
}

impl Settle {
    /// ∫ w over the next `h` seconds, with no arrival in between, and the deficits decayed by it.
    fn advance(&mut self, springs: &[Spring; 2], h: f64) -> f64 {
        let mut integral = self.arrived * h;
        for (deficit, spring) in self.deficit.iter_mut().zip(springs) {
            if *deficit != 0.0 {
                let x = h / spring.tau;
                // τ(1 − e^(−x)), written with exp_m1 so that a short h keeps its digits.
                integral -= *deficit * spring.tau * -(-x).exp_m1();
                *deficit *= (-x).exp();
            }
        }
        integral
    }

    /// A change of the command arrives: the step goes through at once, but for the deficit its
    /// direction's spring holds back.
    fn arrive(&mut self, springs: &[Spring; 2], value: f64) {
        let step = value - self.arrived;
        if step > 0.0 {
            self.deficit[0] += springs[0].kappa * step;
        } else if step < 0.0 {
            self.deficit[1] += springs[1].kappa * step;
        }
        self.arrived = value;
    }
}

/// Marches one column from `t0` to `t1`, applying in order the arrivals `(instant, value)` that
/// fall at or before `t1`. An arrival before `t0` (a delay shortened by a reconfiguration) arrives
/// at `t0`. Returns ∫ w over [t0, t1] and the number of arrivals applied; the arrivals must come
/// in non-decreasing order.
pub(crate) fn march(
    settle: &mut Settle,
    springs: &[Spring; 2],
    t0: f64,
    t1: f64,
    arrivals: impl Iterator<Item = (f64, f64)>,
) -> (f64, usize) {
    let mut t = t0;
    let mut integral = 0.0;
    let mut applied = 0;
    for (at, value) in arrivals {
        if at > t1 {
            break;
        }
        let at = at.max(t);
        integral += settle.advance(springs, at - t);
        t = at;
        settle.arrive(springs, value);
        applied += 1;
    }
    integral += settle.advance(springs, t1 - t);
    (integral, applied)
}

/// One column of the command: the last value sent, its response, and the changes in transit
/// through the delay, in a ring of fixed depth (allocated at construction, never grown).
#[derive(Clone, Debug)]
pub(crate) struct Column {
    /// The last command sent on this column, rad/s.
    pub sent: f64,
    pub settle: Settle,
    /// (instant sent, value), oldest at `head`. Its length is the depth.
    ring: Vec<(f64, f64)>,
    head: usize,
    len: usize,
}

impl Column {
    /// A column at rest under `command`: the command established, nothing in transit.
    pub fn new(command: f64, depth: usize, ring: Vec<(f64, f64)>) -> Column {
        debug_assert_eq!(ring.len(), depth);
        Column {
            sent: command,
            settle: Settle {
                arrived: command,
                deficit: [0.0; 2],
            },
            ring,
            head: 0,
            len: 0,
        }
    }

    pub fn depth(&self) -> usize {
        self.ring.len()
    }

    pub fn in_transit(&self) -> usize {
        self.len
    }

    /// The changes in transit, oldest first, as (instant sent, value).
    pub fn pending(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let depth = self.ring.len();
        (0..self.len).map(move |i| self.ring[(self.head + i) % depth])
    }

    /// Drops the `count` oldest changes, applied by a march.
    pub fn consume(&mut self, count: usize) {
        debug_assert!(count <= self.len);
        if count > 0 {
            self.head = (self.head + count) % self.ring.len();
            self.len -= count;
        }
    }

    /// Queues a change sent at `t`. The caller has checked there is room.
    pub fn push(&mut self, t: f64, value: f64) {
        let depth = self.ring.len();
        debug_assert!(self.len < depth);
        self.ring[(self.head + self.len) % depth] = (t, value);
        self.len += 1;
        self.sent = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPRINGS: [Spring; 2] = [
        Spring {
            kappa: 0.3,
            tau: 1.0,
        },
        Spring {
            kappa: 0.15,
            tau: 2.0,
        },
    ];

    /// ∫ w from the definition: each step's Δ[(x) − κτ(1 − e^(−x/τ))], x after its arrival.
    fn direct(steps: &[(f64, f64, usize)], u0: f64, t0: f64, t1: f64) -> f64 {
        let mut integral = u0 * (t1 - t0);
        for &(at, delta, dir) in steps {
            if at < t1 {
                let x = t1 - at;
                let s = SPRINGS[dir];
                integral += delta * (x - s.kappa * s.tau * (1.0 - (-x / s.tau).exp()));
            }
        }
        integral
    }

    #[test]
    fn the_march_is_the_sum_of_the_steps() {
        // u0 = 1, then +2 at 0.5, −3 at 1.2, +0.5 at 4.0 (arrival instants), marched in pieces.
        let arrivals = [(0.5, 3.0), (1.2, 0.0), (4.0, 0.5)];
        let steps = [(0.5, 2.0, 0), (1.2, -3.0, 1), (4.0, 0.5, 0)];
        let mut settle = Settle {
            arrived: 1.0,
            deficit: [0.0; 2],
        };
        let cuts = [0.0, 0.3, 1.2, 2.0, 4.0, 4.5, 9.0];
        let mut total = 0.0;
        let mut next = 0;
        for w in cuts.windows(2) {
            let (i, n) = march(
                &mut settle,
                &SPRINGS,
                w[0],
                w[1],
                arrivals[next..].iter().copied(),
            );
            total += i;
            next += n;
            let want = direct(&steps, 1.0, 0.0, w[1]);
            assert!(
                (total - want).abs() < 1e-12,
                "at {}: {total} against {want}",
                w[1]
            );
        }
        assert_eq!(next, 3);
        // An arrival before the march's start arrives at its start.
        let mut late = Settle {
            arrived: 0.0,
            deficit: [0.0; 2],
        };
        let (i, n) = march(&mut late, &SPRINGS, 2.0, 3.0, [(1.0, 1.0)].into_iter());
        assert_eq!(n, 1);
        assert!((i - direct(&[(2.0, 1.0, 0)], 0.0, 2.0, 3.0)).abs() < 1e-15);
    }

    #[test]
    fn the_ring_keeps_its_order_across_its_end() {
        let mut column = Column::new(0.0, 3, vec![(0.0, 0.0); 3]);
        column.push(1.0, 1.0);
        column.push(2.0, 2.0);
        column.consume(1);
        column.push(3.0, 3.0);
        column.push(4.0, 4.0);
        assert_eq!(column.in_transit(), 3);
        let seen: Vec<_> = column.pending().collect();
        assert_eq!(seen, vec![(2.0, 2.0), (3.0, 3.0), (4.0, 4.0)]);
        assert_eq!(column.sent, 4.0);
    }
}
