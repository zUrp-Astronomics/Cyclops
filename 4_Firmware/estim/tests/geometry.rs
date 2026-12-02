// SOURCE: cyclops — 4_Firmware/estim/tests/geometry.rs, a singular G
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Near the zenith of an alt-az mount, G loses its column of axis 1 (cos h → 0): what axis 1's
//! shaft does no longer reaches the sky. The filter does not invert G, so it takes such steps —
//! the column exactly zero, G entirely zero, cos h = 6·10⁻¹⁷ — and nothing breaks: each step is
//! accepted, the covariance stays positive definite.
//!
//! **What « its covariance does not close » means, exactly.** A measurement that sees none of a
//! line adds nothing to the line's block of the information matrix P⁻¹: that block — the inverse
//! of the line's covariance *conditional on the other states* — is after the step what it would be
//! after the same step without the measurement. Its marginal covariance can still fall, and does
//! early in a run: the measurement pins e, with which the line was correlated (their sum was
//! measured before). That is not a measurement of the line; it is what the earlier ones already
//! said. A line of axis 2, seen through G's other column, gains information meanwhile, as do
//! axis 1's lines once G is regular again.

mod common;

use common::{Run, Scenario, Schedule, inverse, is_positive_definite};
use cyclops_estim::{Input, Matrix, Outcome, line_index};

/// The block of P⁻¹ of the lines in `slots`, row-major.
fn information(run_filter: &cyclops_estim::Filter, slots: &[usize]) -> Vec<f64> {
    let n = run_filter.dimension();
    let y = inverse(run_filter.covariance(), n);
    let idx: Vec<usize> = slots
        .iter()
        .flat_map(|&l| [line_index(l), line_index(l) + 1])
        .collect();
    idx.iter()
        .flat_map(|&i| idx.iter().map(move |&j| (i, j)))
        .map(|(i, j)| y[i * n + j])
        .collect()
}

fn trace(block: &[f64]) -> f64 {
    let m = (block.len() as f64).sqrt() as usize;
    (0..m).map(|i| block[i * m + i]).sum()
}

/// One step of 0.2 s with a measurement under `geometry`, and the same step without it: the
/// information on axis 1's lines (slots 0, 1) and on axis 2's (slot 2), after each.
fn step(run: &mut Run, geometry: Matrix) -> [[f64; 2]; 2] {
    let t = run.filter.time() + 0.2;
    let angle = run.mount.advance(t);
    let r = run.mount.draw_covariance(run.scenario.sigma);
    let measurement = run.mount.measure_with(r, &geometry);
    let input = Input {
        t,
        command: run.mount.command(),
        angle,
        geometry,
        measurement: Some(measurement),
        freeze: [false; 2],
    };
    let mut twin = run.filter.clone();
    twin.step(&Input {
        measurement: None,
        ..input
    })
    .unwrap();
    assert!(matches!(run.filter.step(&input), Ok(Outcome::Accepted(_))));
    let n = run.filter.dimension();
    assert!(is_positive_definite(run.filter.covariance(), n));
    let without = [information(&twin, &[0, 1]), information(&twin, &[2])];
    let with = [
        information(&run.filter, &[0, 1]),
        information(&run.filter, &[2]),
    ];
    // Returns, for each axis: the relative gain of information, and the largest relative change of
    // an entry of the block.
    let mut out = [[0.0; 2]; 2];
    for a in 0..2 {
        out[a][0] = trace(&with[a]) / trace(&without[a]) - 1.0;
        let norm = trace(&without[a]);
        out[a][1] = with[a]
            .iter()
            .zip(&without[a])
            .map(|(x, y)| (x - y).abs() / norm)
            .fold(0.0, f64::max);
    }
    out
}

#[test]
fn a_singular_geometry_breaks_nothing_and_teaches_nothing_of_what_it_hides() {
    let mut run = Run::new(Scenario::reference(), Schedule::reference(), 13);
    // 20 s: the lines are far from learnt, so what is learnt shows.
    run.play(20.0, |_, _| {});
    // Axis 1's column exactly zero: axis 1's lines learn nothing, axis 2's line learns. The bound
    // 10⁻⁹ is the rounding of the two inversions (measured: 10⁻¹⁵ to 4·10⁻¹⁴), far under the 0.6
    // to 2 % a line seen gains at each step here.
    let mut gained = 0.0;
    for _ in 0..10 {
        let g = run.mount.g();
        let [one, two] = step(&mut run, [[0.0, g[0][1]], [0.0, g[1][1]]]);
        assert!(one[1] < 1e-9, "axis 1's information moved by {:e}", one[1]);
        gained += two[0];
    }
    assert!(gained > 0.1, "axis 2's line gained {gained}");
    // G entirely zero: no line learns.
    for _ in 0..5 {
        let [one, two] = step(&mut run, [[0.0; 2]; 2]);
        assert!(one[1] < 1e-9 && two[1] < 1e-9);
    }
    // At the zenith of the simulated sky, cos h = 6·10⁻¹⁷: ill-conditioned, accepted.
    run.mount.geometry.altitude = std::f64::consts::FRAC_PI_2;
    run.mount.geometry.altitude_rate = 0.0;
    for _ in 0..5 {
        let g = run.mount.g();
        assert!(g[0][0].abs() < 1e-15 && g[1][0].abs() < 1e-15);
        step(&mut run, g);
    }
    // G regular again: axis 1's lines learn at once.
    run.mount.geometry = Scenario::reference().geometry;
    let g = run.mount.g();
    let [one, _] = step(&mut run, g);
    assert!(one[0] > 0.01, "axis 1's lines gained {}", one[0]);
}
