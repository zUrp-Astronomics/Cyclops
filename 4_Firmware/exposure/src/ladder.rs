// SOURCE: cyclops — 4_Firmware/exposure/src/ladder.rs, the ladder of settings the policy proposes
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
//
// The ladder is built once, at construction, and never grows: the memory of the policy is known
// there (rule 3 of the kernel). Its order is the rule « the pose first, the gain beyond the pose's
// ceiling »: every rung below the ceiling has the lowest gain; every rung above it has the
// ceiling's pose. The README says why.

use crate::{Camera, Error, MAX_RUNGS, Need, RUNG_RATIO, START_EXPOSURE, Setting};

/// A rung: a setting, and the natural logarithm of its brightness t·g (ln s), kept to map a frame
/// onto the ladder without recomputing it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rung {
    pub(crate) setting: Setting,
    pub(crate) ln_brightness: f64,
}

impl Rung {
    fn new(exposure: f64, gain: f64) -> Rung {
        Rung {
            setting: Setting { exposure, gain },
            ln_brightness: exposure.ln() + gain.ln(),
        }
    }
}

/// Builds the ladder of a validated camera and need: the camera's minimum pose, the poses
/// 0.1 s × √2^k strictly between it and the ceiling (the shorter of the camera's maximum and the
/// cadence's), the ceiling; then, at the ceiling's pose, the gains gain_min × √2^k up to the
/// camera's maximum gain, which ends the ladder.
///
/// A pose or a gain of the geometric series closer than √RUNG_RATIO (a quarter stop) to an end of
/// its range is dropped: the end stands for it, and no rung is a useless step of a few per cent.
/// The one exception is the start, 0.1 s, kept whenever it lies strictly inside the range: the
/// policy starts there (spec, § La mesure: « Elle part de 100 ms »).
pub(crate) fn build(camera: &Camera, need: &Need) -> Result<Vec<Rung>, Error> {
    let low = camera.exposure_min;
    let ceiling = camera.exposure_max.min(need.exposure_max);
    let ln_ratio = RUNG_RATIO.ln();
    // An upper bound of the number of rungs, computed before any allocation: a ratio that
    // overflows gives an infinite span, which is refused like a long one.
    let span =
        (ceiling / low).ln() / ln_ratio + (camera.gain_max / camera.gain_min).ln() / ln_ratio;
    if !(span.is_finite() && span + 4.0 <= MAX_RUNGS as f64) {
        return Err(Error::LadderTooLong);
    }
    let mut rungs = Vec::with_capacity(span as usize + 4);
    let clearance = RUNG_RATIO.sqrt();

    rungs.push(Rung::new(low, camera.gain_min));
    if ceiling > low {
        // The integers k for which 0.1 × √2^k can lie in (low, ceiling); one more on each side
        // absorbs the rounding of the logarithms. The span check above bounds their number.
        let first = ((low / START_EXPOSURE).ln() / ln_ratio).floor() as i64 - 1;
        let last = ((ceiling / START_EXPOSURE).ln() / ln_ratio).ceil() as i64 + 1;
        for k in first..=last {
            // |k| is below 2200 for any finite positive pose: the conversion is exact.
            let exposure = START_EXPOSURE * RUNG_RATIO.powi(k as i32);
            let inside = exposure > low && exposure < ceiling;
            let clear = exposure / low >= clearance && ceiling / exposure >= clearance;
            if inside && (clear || k == 0) {
                rungs.push(Rung::new(exposure, camera.gain_min));
            }
        }
        rungs.push(Rung::new(ceiling, camera.gain_min));
    }
    if camera.gain_max > camera.gain_min {
        let mut k = 1;
        loop {
            let gain = camera.gain_min * RUNG_RATIO.powi(k);
            if gain * clearance > camera.gain_max {
                break;
            }
            rungs.push(Rung::new(ceiling, gain));
            k += 1;
        }
        rungs.push(Rung::new(ceiling, camera.gain_max));
    }
    Ok(rungs)
}

/// The rung whose brightness is nearest the frame's, in logarithm; the lower one on a tie.
pub(crate) fn nearest(rungs: &[Rung], ln_brightness: f64) -> usize {
    let mut best = 0;
    let mut distance = f64::INFINITY;
    for (index, rung) in rungs.iter().enumerate() {
        let d = (rung.ln_brightness - ln_brightness).abs();
        if d < distance {
            best = index;
            distance = d;
        }
    }
    best
}
