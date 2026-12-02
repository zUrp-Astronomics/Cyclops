// SOURCE: cyclops — 4_Firmware/centroid/tests/determinism.rs, identical runs identical bit for bit
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! **Two identical runs are identical bit for bit**: the same window measured twice, by the same
//! `Centroider` after other windows (its working memory reused) or by a fresh one, gives the same
//! bits in every field. And the window's frame coordinates: a window cut from a larger frame by
//! its stride and origin gives the star of its compact copy, moved by the origin exactly.

mod common;

use common::*;
use cyclops_centroid::{Guess, Star, Window};

fn bits(star: &Star) -> Vec<u64> {
    let mut v: Vec<u64> = star.position.iter().map(|x| x.to_bits()).collect();
    v.extend(star.covariance.iter().flatten().map(|x| x.to_bits()));
    v.extend(
        [
            star.flux,
            star.flux_sigma,
            star.fwhm,
            star.background,
            star.snr,
        ]
        .map(f64::to_bits),
    );
    v
}

fn images() -> Vec<(usize, Vec<u16>)> {
    let mut rng = Rng::new(99);
    let mut out = vec![];
    for (fwhm, snr, profile) in [
        (1.5, 100.0, Profile::Gaussian),
        (2.5, 10.0, Profile::Moffat(2.5)),
        (0.7, 500.0, Profile::Moffat(4.0)),
        (5.0, 30.0, Profile::Gaussian),
    ] {
        let side = side(fwhm, profile);
        let mid = ((side - 1) / 2) as f64;
        let t = Truth {
            x: mid + rng.range(-0.5, 0.5),
            y: mid + rng.range(-0.5, 0.5),
            flux: flux_for_snr(snr, fwhm, profile, side),
            fwhm,
            profile,
        };
        let scene = Scene {
            width: side,
            height: side,
            sky: SKY,
            stars: vec![t],
        };
        out.push((side, scene.render(Some(&mut rng))));
    }
    out
}

#[test]
fn bit_for_bit() {
    let images = images();
    let largest = images.iter().map(|(s, _)| *s).max().unwrap();
    let mut reused = centroider(largest);
    let first: Vec<_> = images
        .iter()
        .map(|(s, px)| {
            (
                bits(&measure(&mut reused, px, *s, None)),
                measure(&mut reused, px, *s, None).flags,
            )
        })
        .collect();
    // Again, in the reverse order, on the same centroider; then each on a fresh one.
    for (k, (s, px)) in images.iter().enumerate().rev() {
        let star = measure(&mut reused, px, *s, None);
        assert_eq!(bits(&star), first[k].0, "image {k}, reused");
        assert_eq!(star.flags, first[k].1);
        let mut fresh = centroider(largest);
        let star = measure(&mut fresh, px, *s, None);
        assert_eq!(bits(&star), first[k].0, "image {k}, fresh");
    }
}

#[test]
fn stride_and_origin() {
    let (side, compact) = images().swap_remove(0);
    // The window placed at (37, 12) in a frame 64 pixels wide, the rest of the frame garbage.
    let (stride, origin) = (64usize, [37u32, 12u32]);
    let rows = 12 + side + 3;
    let mut frame = vec![u16::MAX; stride * rows];
    for j in 0..side {
        for i in 0..side {
            frame[(12 + j) * stride + 37 + i] = compact[j * side + i];
        }
    }
    let start = 12 * stride + 37;
    let mut c = centroider(side);
    let mid = ((side - 1) / 2) as f64;
    let guess = Guess {
        position: [mid, mid],
        fwhm: None,
    };
    let a = c
        .measure(
            &Window {
                pixels: &compact,
                width: side,
                height: side,
                stride: side,
                origin: [0, 0],
            },
            &guess,
        )
        .unwrap();
    let b = c
        .measure(
            &Window {
                pixels: &frame[start..],
                width: side,
                height: side,
                stride,
                origin,
            },
            &guess,
        )
        .unwrap();
    assert_eq!(b.position[0], a.position[0] + 37.0);
    assert_eq!(b.position[1], a.position[1] + 12.0);
    assert_eq!(bits(&a)[2..], bits(&b)[2..]);
    assert_eq!(a.flags, b.flags);
}
