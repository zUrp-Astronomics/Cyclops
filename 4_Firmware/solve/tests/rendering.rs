// SOURCE: cyclops — 4_Firmware/solve/tests/rendering.rs
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active

//! The synthetic images themselves, not through the solver (#321): the generator is SplitMix64
//! (its reference outputs), its uniform and normal draws are what the module says; the noise of
//! a flat field is Gaussian of σ, drawn in order; a star is a Gaussian of its flux, centred at its
//! place, of its σ, drawn within its reach and nowhere else; and a catalogue star is in the image
//! when its centre is within the edges of the pixels, `−0.5` to `width − 0.5`. These pieces make
//! the witnesses **and** the negative corpus (`tests/common`): a rendering or a draw that is not
//! what it says leaves both proving less than they claim.

mod common;

use cyclops_solve::synthetic::{self, Pointing, Random};

/// SplitMix64's first five outputs for three seeds, from the reference implementation:
/// Sebastiano Vigna's `splitmix64.c` (public domain; <https://prng.di.unimi.it/splitmix64.c>,
/// SHA-256 `920282fcf60da413d5d823b4049b4962db16816de59d5cc63507d816f2938742` on 2026-10-21),
/// its state `x` set to the seed and `next()` called five times, compiled with the pod's `cc`.
/// Seed 0's first output, `0xE220A8397B1DCDAF`, is the one the generator's users quote.
const REFERENCE: [(u64, [u64; 5]); 3] = [
    (
        0,
        [
            0xE220_A839_7B1D_CDAF,
            0x6E78_9E6A_A1B9_65F4,
            0x06C4_5D18_8009_454F,
            0xF88B_B8A8_724C_81EC,
            0x1B39_896A_51A8_749B,
        ],
    ),
    (
        1,
        [
            0x910A_2DEC_8902_5CC1,
            0xBEEB_8DA1_658E_EC67,
            0xF893_A2EE_FB32_555E,
            0x71C1_8690_EE42_C90B,
            0x71BB_54D8_D101_B5B9,
        ],
    ),
    (
        1_234_567,
        [
            0x599E_D017_FB08_FC85,
            0x2C73_F084_5854_0FA5,
            0x883E_BCE5_A3F2_7C77,
            0x3FBE_F740_E917_7B3F,
            0xE3B8_3467_08CB_5ECD,
        ],
    ),
];

/// A uniform draw in [0, 1) from 64 bits: their top 53, over 2⁵³ (the conversion Vigna gives
/// with the generator, exact in binary64).
fn top_53_bits(bits: u64) -> f64 {
    (bits >> 11) as f64 / 9_007_199_254_740_992.0
}

#[test]
fn the_generator_is_splitmix64() {
    for (seed, outputs) in REFERENCE {
        let mut random = Random::new(seed);
        let drawn: Vec<u64> = (0..5).map(|_| random.next_u64()).collect();
        assert_eq!(drawn, outputs, "seed {seed}");
    }
}

#[test]
fn a_uniform_draw_is_the_top_53_bits_of_an_output() {
    for (seed, outputs) in REFERENCE {
        let mut random = Random::new(seed);
        for bits in outputs {
            let u = random.uniform();
            assert_eq!(u, top_53_bits(bits), "seed {seed}");
            assert!((0.0..1.0).contains(&u));
        }
    }
}

#[test]
fn a_normal_draw_is_box_muller_over_two_uniform_draws() {
    // Box–Muller (Box and Muller, 1958): `√(−2 ln u₁) · cos(2π u₂)` for `u₁` in (0, 1] and `u₂`
    // in [0, 1); `u₁` is one minus a draw, so that it is never 0. Two outputs per normal draw.
    for (seed, outputs) in REFERENCE {
        let mut random = Random::new(seed);
        for pair in outputs[..4].chunks(2) {
            let (u1, u2) = (1.0 - top_53_bits(pair[0]), top_53_bits(pair[1]));
            let expected = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            let drawn = random.gaussian();
            assert!(
                (drawn - expected).abs() <= 1e-15 * expected.abs().max(1.0),
                "seed {seed}: {drawn} against {expected}"
            );
        }
    }
}

#[test]
fn the_noise_is_added_in_the_order_of_the_draws() {
    // « The same inputs give the same image »: pixel i gets σ times the i-th normal draw of the
    // seed, added to what it holds.
    let (sigma, seed) = (5.0f32, 1);
    let mut pixels = vec![200.0f32; 1000];
    pixels[3] = -7.5;
    let before = pixels.clone();
    synthetic::add_noise(&mut pixels, sigma, seed);
    let mut random = Random::new(seed);
    for (i, (pixel, was)) in pixels.iter().zip(&before).enumerate() {
        let expected = was + sigma * random.gaussian() as f32;
        assert_eq!(*pixel, expected, "pixel {i}");
    }
}

#[test]
fn the_noise_of_a_flat_field_is_gaussian_of_sigma() {
    // A flat field of the tests' size, N = 1014 × 760 = 770 640 pixels at 0, noise of σ = 5 from
    // the default rendering's seed. For N independent normal draws of σ, the mean has a standard
    // error of σ/√N = 0.005 70, the standard deviation one of σ/√(2(N − 1)) = 0.004 03, and the
    // fraction within ±σ is p = 0.682 689 (the normal law's, erf(1/√2)) with a standard error of
    // √(p(1 − p)/N) = 0.000 530. Each is held to five of its standard errors: a normal generator
    // passes for all but about one seed in two million per bound; one that is not normal, or not
    // of σ, does not (a Box–Muller angle of 2π/u₂ instead of 2πu₂ has a mean of about 0.05σ,
    // 44 standard errors).
    let (sigma, seed) = (5.0f64, 1);
    let mut pixels = common::flat(0.0);
    synthetic::add_noise(&mut pixels, sigma as f32, seed);
    let n = pixels.len() as f64;
    assert_eq!(n, 770_640.0);
    let mean = pixels.iter().map(|&p| f64::from(p)).sum::<f64>() / n;
    let variance = pixels
        .iter()
        .map(|&p| (f64::from(p) - mean).powi(2))
        .sum::<f64>()
        / (n - 1.0);
    let within = pixels
        .iter()
        .filter(|&&p| f64::from(p).abs() < sigma)
        .count() as f64
        / n;
    let p = 0.682_689_492_137_085_9;
    println!(
        "noise σ = {sigma}: mean {mean:.5}, standard deviation {:.5}, within ±σ {within:.5}",
        variance.sqrt()
    );
    assert!(mean.abs() < 5.0 * sigma / n.sqrt(), "mean {mean}");
    assert!(
        (variance.sqrt() - sigma).abs() < 5.0 * sigma / (2.0 * (n - 1.0)).sqrt(),
        "standard deviation {}",
        variance.sqrt()
    );
    assert!(
        (within - p).abs() < 5.0 * (p * (1.0 - p) / n).sqrt(),
        "within ±σ {within}"
    );
}

/// The pixels a star touches in a `width`-wide image: `(column, line, value)` of every non-zero
/// pixel.
fn touched(pixels: &[f32], width: usize) -> Vec<(i64, i64, f64)> {
    pixels
        .iter()
        .enumerate()
        .filter(|(_, value)| **value != 0.0)
        .map(|(i, value)| ((i % width) as i64, (i / width) as i64, f64::from(*value)))
        .collect()
}

#[test]
fn a_star_is_a_gaussian_of_its_flux_at_its_place_of_its_width() {
    // A star alone on a field at 0. A Gaussian of σ sampled at whole pixels sums, centres and
    // spreads as the continuous one to e^(−2π²σ²) (Poisson's summation): 4.5e−13 at σ = 1.2,
    // 6e−35 at σ = 2. What departs from it is the cut at the reach, ceil(4σ) pixels from the
    // star's nearest pixel (5 at σ = 1.2, 8 at σ = 2): the pixels left out, per axis, at their
    // distances d from the star, each holding φ(d/σ)/σ of the flux (φ the normal density).
    // - (30.3, 20.6), σ = 1.2: columns left out from 5.7 and 6.3 px, lines from 5.6 and 6.4 px;
    //   mass left out 4.6e−6 and 6.4e−6, 1.1e−5 in all; the centre moved by the one-sided loss,
    //   d × mass, 2.4e−5 px in columns and 3.5e−5 px in lines; the variance short of
    //   Σ d² φ(d/σ)/σ, 1.5e−4 and 2.0e−4 px².
    // - (40.0, 30.0), σ = 2: left out from 9 px (4.5σ) on each side; 1.8e−5 per axis, 3.5e−5 in
    //   all; the centre exact by symmetry; the variance short of 1.4e−3 px².
    // Each value is stored in an f32, 6e−8 of itself. So: the sum within 2e−5 and 5e−5 of the
    // flux, the centre within 1e−4 px, the variance within 5e−4 px² and 3e−3 px² of σ².
    let (width, height) = (80usize, 60usize);
    for (column, line, sigma, flux, sum_tolerance, variance_tolerance) in [
        (30.3, 20.6, 1.2f32, 10_000.0f32, 2e-5, 5e-4),
        (40.0, 30.0, 2.0, 50_000.0, 5e-5, 3e-3),
    ] {
        let mut pixels = vec![0.0f32; width * height];
        synthetic::add_star(&mut pixels, width as u32, column, line, flux, sigma);
        let star = touched(&pixels, width);
        let sum: f64 = star.iter().map(|p| p.2).sum();
        let mean_c = star.iter().map(|p| p.0 as f64 * p.2).sum::<f64>() / sum;
        let mean_l = star.iter().map(|p| p.1 as f64 * p.2).sum::<f64>() / sum;
        let var_c = star
            .iter()
            .map(|p| (p.0 as f64 - mean_c).powi(2) * p.2)
            .sum::<f64>()
            / sum;
        let var_l = star
            .iter()
            .map(|p| (p.1 as f64 - mean_l).powi(2) * p.2)
            .sum::<f64>()
            / sum;
        let name = format!("star at ({column}, {line}), σ {sigma}, flux {flux}");
        println!(
            "{name}: sum {sum:.3}, centre ({mean_c:.6}, {mean_l:.6}), variance ({var_c:.6}, \
             {var_l:.6}), {} pixels",
            star.len()
        );
        assert!(
            (sum / f64::from(flux) - 1.0).abs() < sum_tolerance,
            "{name}: sum {sum}"
        );
        assert!(
            (mean_c - column).abs() < 1e-4 && (mean_l - line).abs() < 1e-4,
            "{name}: centre ({mean_c}, {mean_l})"
        );
        let sigma2 = f64::from(sigma).powi(2);
        assert!(
            (var_c - sigma2).abs() < variance_tolerance
                && (var_l - sigma2).abs() < variance_tolerance,
            "{name}: variance ({var_c}, {var_l})"
        );

        // Drawn within its reach and nowhere else: every pixel of the square of ceil(4σ) around
        // the star's nearest pixel, and none outside it (the farthest corner of the square, under
        // 6σ off, still holds more than an f32's smallest value).
        let reach = (4.0 * f64::from(sigma)).ceil() as i64;
        let (c0, l0) = (column.round() as i64, line.round() as i64);
        let inside = |c: i64, l: i64| (c - c0).abs() <= reach && (l - l0).abs() <= reach;
        assert!(
            star.iter().all(|p| inside(p.0, p.1)),
            "{name}: a pixel beyond the reach {reach}"
        );
        assert_eq!(
            star.len() as i64,
            (2 * reach + 1).pow(2),
            "{name}: the square of the reach {reach}"
        );
    }
}

#[test]
fn a_star_at_the_edge_is_cut_by_the_image() {
    // Near a corner the square of the reach (5 pixels at σ = 1.2) is cut by the image: the
    // pixels drawn are those of the square inside the image, and the flux of the rest is lost.
    // What is kept is the flux times the share of each axis on the pixels kept, the circular
    // Gaussian being the product of two of one axis: Σ φ((k − 0.2)/σ)/σ over columns 0 to 5,
    // times Σ φ((l − 14.7)/σ)/σ over lines 10 to 15 (about 0.73 and 0.75), each pixel's value
    // stored in an f32, 6e−8 of itself.
    let (width, height) = (20usize, 16usize);
    let mut pixels = vec![0.0f32; width * height];
    synthetic::add_star(&mut pixels, width as u32, 0.2, 14.7, 10_000.0, 1.2);
    let star = touched(&pixels, width);
    // Columns 0 to 5 (the nearest pixel is 0), lines 10 to 15 (the nearest is 15, the last).
    assert_eq!(star.len(), 6 * 6);
    assert!(
        star.iter()
            .all(|p| (0..=5).contains(&p.0) && (10..=15).contains(&p.1))
    );
    let sum: f64 = star.iter().map(|p| p.2).sum();
    let sigma = 1.2f64;
    let share = |range: std::ops::RangeInclusive<i32>, at: f64| -> f64 {
        range
            .map(|k| {
                let z = (f64::from(k) - at) / sigma;
                (-z * z / 2.0).exp() / (sigma * (2.0 * std::f64::consts::PI).sqrt())
            })
            .sum()
    };
    let kept = 10_000.0 * share(0..=5, 0.2) * share(10..=15, 14.7);
    println!("star at the corner: {sum:.3} of {kept:.3} expected");
    assert!((sum / kept - 1.0).abs() < 1e-6, "{sum} against {kept}");
}

/// The pointing that puts the catalogue star `index` of `database` at `(column, line)` in an image
/// of `width × height` pixels and horizontal field `field_deg` (`synthetic::project_stars`'s
/// geometry: a pinhole, column right, line down, the image's up at the position angle `roll`).
///
/// The gnomonic projection keeps the bearings from the image centre: the star is at the angle
/// `θ = atan(r / f)` from the centre, `r` its distance to the centre in pixels and `f` the focal
/// length in pixels, and in the direction `atan2(−dx, −dy)` from the image's up towards the left,
/// which is East. So the centre is taken at `θ` from the star, along any bearing (here North), and
/// the roll is the star's position angle seen from the centre minus that direction.
fn pointing_putting_a_star_at(
    database: &tetra3::SolverDatabase,
    index: usize,
    (column, line): (f64, f64),
    field_deg: f64,
    (width, height): (u32, u32),
) -> Pointing {
    let v = database.star_vectors[index].map(f64::from);
    let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (ra_s, dec_s) = (v[1].atan2(v[0]), (v[2] / norm).asin());
    let focal = (f64::from(width) / 2.0) / (field_deg.to_radians() / 2.0).tan();
    let (dx, dy) = (
        column - f64::from(width - 1) / 2.0,
        line - f64::from(height - 1) / 2.0,
    );
    let theta = (dx.hypot(dy) / focal).atan();
    // The point at θ North of the star: the same right ascension.
    let (ra_c, dec_c) = (ra_s, dec_s + theta);
    assert!(
        dec_c < std::f64::consts::FRAC_PI_2,
        "the centre past the pole"
    );
    // The star's position angle from the centre, North through East.
    let delta = ra_s - ra_c;
    let pa = (delta.sin() * dec_s.cos())
        .atan2(dec_c.cos() * dec_s.sin() - dec_c.sin() * dec_s.cos() * delta.cos());
    let direction = (-dx).atan2(-dy);
    Pointing {
        ra_deg: ra_c.to_degrees().rem_euclid(360.0),
        dec_deg: dec_c.to_degrees(),
        roll_deg: (pa - direction).to_degrees().rem_euclid(360.0),
    }
}

#[test]
fn a_star_is_in_the_image_when_its_centre_is_within_the_pixels_edges() {
    // The edges of the image are those of its pixels: from −0.5 to `width − 0.5` in columns, from
    // −0.5 to `height − 0.5` in lines, the first pixel's centre at 0. A catalogue star put a tenth
    // of a pixel inside each edge is in the image, a tenth outside is not. The star is the
    // database's first (its brightest), put there by the pointing; its place comes back to 1e−6 px
    // (the geometry above is exact but for binary64's rounding, the star's vector in f32 used by
    // both sides).
    let solver = common::solver();
    let database = solver.database();
    let (width, height) = (common::WIDTH, common::HEIGHT);
    let (w, h) = (f64::from(width), f64::from(height));
    let (cx, cy) = ((w - 1.0) / 2.0, (h - 1.0) / 2.0);
    for (place, inside) in [
        ((-0.4, cy), true),
        ((-0.6, cy), false),
        ((w - 0.6, cy), true),
        ((w - 0.4, cy), false),
        ((cx, -0.4), true),
        ((cx, -0.6), false),
        ((cx, h - 0.6), true),
        ((cx, h - 0.4), false),
        ((-0.4, -0.4), true),
        ((w - 0.6, h - 0.6), true),
    ] {
        let pointing = pointing_putting_a_star_at(database, 0, place, 22.0, (width, height));
        let stars = synthetic::project_stars(database, &pointing, 22.0, width, height);
        let found = stars
            .iter()
            .find(|star| (star.0 - place.0).abs() < 0.05 && (star.1 - place.1).abs() < 0.05);
        match (found, inside) {
            (Some(star), true) => assert!(
                (star.0 - place.0).abs() < 1e-6 && (star.1 - place.1).abs() < 1e-6,
                "{place:?}: projected at ({}, {})",
                star.0,
                star.1
            ),
            (None, false) => {
                // Out of the image, but where it was put: a field one pixel wider on each side
                // (the same focal length) holds it, one pixel further from each edge.
                let wider = synthetic::project_stars(
                    database,
                    &pointing,
                    2.0 * ((w / 2.0 + 1.0) * (11f64.to_radians().tan()) / (w / 2.0))
                        .atan()
                        .to_degrees(),
                    width + 2,
                    height + 2,
                );
                assert!(
                    wider
                        .iter()
                        .any(|star| (star.0 - place.0 - 1.0).abs() < 1e-6
                            && (star.1 - place.1 - 1.0).abs() < 1e-6),
                    "{place:?}: not where it was put"
                );
            }
            (Some(star), false) => panic!("{place:?}: outside the edges, in the image at {star:?}"),
            (None, true) => panic!("{place:?}: inside the edges, not in the image"),
        }
    }
}
