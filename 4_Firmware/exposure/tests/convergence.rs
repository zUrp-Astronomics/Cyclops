// SOURCE: cyclops — 4_Firmware/exposure/tests/convergence.rs, the climb from 100 ms to the aim
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// From 100 ms the policy reaches the aim in a bounded number of frames: each climb takes at least
// one rung, so the frames are at most the rungs between the start and the rung reached (README,
// « Convergence »); taken `delay` frames late, each proposal is given again by the frames taken
// before it applies, never overshot.

mod common;

use common::{CAMERA, CLEAR, NEED, NOMINAL, Step, World, mean_found, run, rung};
use cyclops_exposure::{Need, Policy, State};

/// The first frame taken at a setting that has the aim.
fn reached(steps: &[Step], aim: u32) -> usize {
    steps
        .iter()
        .position(|s| s.found >= aim as usize)
        .expect("the aim is reached")
}

/// The lowest rung whose mean measured count reaches the aim: where a climb that never overshoots
/// stops.
fn first_enough(policy: &Policy, world: &World, aim: u32) -> usize {
    policy
        .ladder()
        .position(|s| mean_found(world, s, CLEAR, 400, 99) >= f64::from(aim))
        .expect("the aim is in reach")
}

fn converges(need: Need, world: &World, delay: usize, bound: usize) {
    let target = first_enough(
        &Policy::new(CAMERA, need).expect("valid"),
        world,
        need.stars,
    );
    for seed in 0..20 {
        let mut policy = Policy::new(CAMERA, need).expect("valid");
        let start = rung(&policy, policy.initial());
        let steps = run(&mut policy, world, 300, delay, seed, |_| CLEAR);
        let at = reached(&steps, need.stars);
        let first = rung(&policy, steps[at].setting);
        // Within the bound written for this sky, and within the general one: one frame per rung
        // climbed, each proposal taken `delay` frames late.
        assert!(
            at <= bound,
            "seed {seed}: aim reached at frame {at}, bound {bound}"
        );
        assert!(
            at <= (first - start) * (delay + 1),
            "seed {seed}: {at} frames for {} rungs",
            first - start
        );
        // Then at most one more move: a climb of one rung, the day the count of a rung at the
        // limit dips under the aim (the hysteresis then keeps the rung above: tests/hysteresis.rs).
        let later: Vec<usize> = steps[at..]
            .iter()
            .map(|s| rung(&policy, s.setting))
            .collect();
        let last = *later.last().expect("frames");
        assert!(
            last == first || last == first + 1,
            "seed {seed}: {first} then {last}"
        );
        assert!(
            later.windows(2).all(|w| w[1] >= w[0]),
            "seed {seed}: it came down"
        );
        // At the aim: the rung where the mean count first reaches it, or the one just below, the
        // count measured there drawn over the aim by its noise (the SNR noise of the stars at the
        // threshold), or the one above, drawn under. A rung multiplies the count by 1.25 to 1.6
        // on this sky, more than the count's noise (√N ≤ 13 at the aims tested).
        assert!(
            last + 1 >= target && last <= target + 1,
            "seed {seed}: rung {last}, the aim's {target}"
        );
        // Nothing but the aim kept from there, every frame at the final rung.
        for step in steps[at..]
            .iter()
            .filter(|s| rung(&policy, s.setting) == last)
        {
            assert!(step.found >= need.stars as usize, "seed {seed}");
            assert_eq!(step.proposal.state, State::Stable);
        }
    }
}

#[test]
fn from_100_ms_to_the_aim_in_a_few_frames() {
    // 20 stars brighter than V = 8 in the field, 60 aimed at: about 0.3 to 0.4 s, 3 or 4 rungs
    // above the start. Written bound: 5 frames.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    converges(NEED, &world, 0, 5);
}

#[test]
fn a_deeper_aim_needs_more_rungs_not_more_than_one_frame_each() {
    // 150 stars aimed at on the same field: about 1 s, 6 to 7 rungs above the start, climbed by
    // jumps sized on the shortfall. Written bound: 7 frames.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    let need = Need { stars: 150, ..NEED };
    converges(need, &world, 0, 7);
}

#[test]
fn proposals_applied_late_do_not_overshoot() {
    // Ring 2 applies each proposal two frames late, as a camera pipeline does: the frames taken
    // meanwhile give the same proposal again. The same rung is reached, in three times the frames.
    let world = World::field(NOMINAL, 20.0, 10.5, 1);
    converges(NEED, &world, 2, 15);
    let need = Need { stars: 150, ..NEED };
    converges(need, &world, 2, 21);
}
