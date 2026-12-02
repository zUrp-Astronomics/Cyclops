// SOURCE: cyclops — 4_Firmware/centroid/tests/phase_bias.rs, the phase bias at 1.5 px against the statistics
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active
// REVISED: 2026-10-21, #313: at 1.6 px, the bottom of the required domain; its tolerance from δ

//! **At 1.6 px, the bottom of the required domain, the residual phase bias is small before the
//! statistical uncertainty at SNR 100**,
//! on the model's family and on the two profiles it does not suppose; and the fit beats the
//! barycentre with threshold of reference (PHD2's, `common`) on the same images.
//!
//! The bias is the error of a noiseless image (the expected values rounded to the ADC's codes, at
//! the flux of SNR 100), on a grid of 16 × 16 phases of the centre within a pixel, in x; σ is the
//! crate's statistical standard deviation of x at that flux.
//!
//! What « small » is: a bias b adds `b²/σ²` to the variance of the whitened errors, and the
//! calibration admits δ = 0.10 of model bias on that variance (`tests/calibration.rs`). An RMS of
//! 0.2 σ adds 0.04, under half of δ: the bias does not use up the margin at SNR 100. The worst
//! phase is held under 0.3 σ (0.09 of variance, under δ). Measured: the README's table.
//!
//! The gain over the barycentre with threshold: its RMS bias over the fit's, asserted above 5
//! (measured 12 to 20 at SNR 100).

mod common;

use common::*;

#[test]
fn small_before_the_statistics_at_1_6_px_and_snr_100() {
    for profile in [
        Profile::Gaussian,
        Profile::Moffat(2.5),
        Profile::Moffat(4.0),
    ] {
        let b = phase_bias(profile, 1.6, 100.0, 16, 0);
        let what = profile.name();
        eprintln!(
            "{what}: bias RMS {:.2e} px, max {:.2e} px, σ {:.2e} px; threshold RMS {:.2e} px",
            b.rms, b.max, b.sigma, b.threshold_rms
        );
        assert_eq!(b.skipped, 0, "{what}: a noiseless fit did not converge");
        assert!(
            b.rms <= 0.2 * b.sigma,
            "{what}: RMS {:.3} σ",
            b.rms / b.sigma
        );
        assert!(
            b.max <= 0.3 * b.sigma,
            "{what}: max {:.3} σ",
            b.max / b.sigma
        );
        assert!(
            b.threshold_rms >= 5.0 * b.rms,
            "{what}: gain {:.1} over the barycentre with threshold",
            b.threshold_rms / b.rms
        );
    }
}
