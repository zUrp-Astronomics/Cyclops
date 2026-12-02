// SOURCE: cyclops — 4_Firmware/pec/src/lib.rs, the search of the lines of an axis's periodic error
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! `cyclops-pec`: the search of the **lines** of an axis's periodic error, in the domain of its
//! motor shaft's angle φ (#231).
//!
//! The periodic error of an axis is a function of its motor shaft's angle, Δθ(φ), a sum of lines
//! `A·sin(k·φ + ψ)` where **k is in cycles per motor turn** (radians of phase per radian of φ), not
//! an integer in general: 200 for the full step of a 200-step motor, 50 for its electrical period,
//! below 1 for a stage after the motor. The board knows only the total reduction: the lines are
//! **searched**, without assuming a single period (the workshop's
//! `syntheses/2026-10-18-modele-boucle-fermee.md` § 3; its annex C § 2.3, § 3.3).
//!
//! [`search`] takes the samples of one axis (φ, the residual y, its uncertainty σ), a band of k
//! and a false-alarm level, and returns the significant lines with their uncertainties and the
//! false-alarm probability of each, and the limits of what the data can see.
//!
//! A brick of the core, ring 0 (the workshop's `plans/anneaux-noyau.md`): pure and deterministic
//! (no clock, no I/O, no thread, no global state, no randomness), total (every input gives a
//! result or a typed [`Error`], never a panic), bounded (memory and time by the data's size and the
//! band's width, capped by [`MAX_MESH`] and [`MAX_LINES`]). Its output types are its own: the filter
//! that will hold the lines (`estim`) has its own, and ring 2 converts.
//!
//! The algorithm, its reasons, its limits and what each test proves: `README.md`.

mod fap;
mod fft;
mod fit;
mod scan;

use fit::{Basis, Data, LINE, Model, TREND, Trial, Wave};
use std::f64::consts::PI;
use std::fmt;

/// The most lines a search fits. A bound of the search's time (one pass per line) and of its fit
/// (3 + 3·16 parameters); the periodic error of a mount has a handful of lines (the motor's full
/// step and electrical period, each stage after it, their harmonics). [`Lines::capped`] says when
/// the search stopped there.
pub const MAX_LINES: usize = 16;

/// The largest mesh of the scan, in points (2²⁰): a bound of the search's memory (about 36 bytes
/// per point, 38 MB at the bound). The mesh grows as the span of φ times the band's top
/// (`README.md`, « Bounded »); beyond it the search is refused ([`Error::MeshTooLarge`]).
pub const MAX_MESH: usize = 1 << 20;

/// The grid of the scan oversamples the resolution at least this many times: a peak between two
/// grid points loses at most 5 % of its gain (sinc² at an eighth of the resolution).
const OVERSAMPLE: f64 = 4.0;

/// A line is reported from this many cycles over the span of φ: below, it is not told from the
/// trend (`README.md`, « The long lines »).
const MIN_CYCLES: f64 = 2.0;

/// The fit follows a line down to 1/LONGEST cycle over the span of φ (`README.md`, « The long
/// lines »).
const LONGEST: f64 = 4.0;

/// One sample of an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// The motor shaft's angle, rad, from a continuous counter: it may increase, decrease, stop.
    pub phi: f64,
    /// The axis's residual, rad: its uncorrected position minus the trend the caller knows.
    pub y: f64,
    /// The uncertainty of `y`, rad, > 0. The search uses the σ as relative weights and measures
    /// their scale on the residuals ([`Lines::sigma_scale`]).
    pub sigma: f64,
}

/// A band of wavenumbers, in cycles per motor turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub min: f64,
    pub max: f64,
}

/// A line found: `amplitude·sin(k·(φ − phi_ref) + phase)`, `phi_ref` that of the [`Lines`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// The wavenumber, cycles per motor turn, and its standard uncertainty.
    pub k: f64,
    pub k_sigma: f64,
    /// The amplitude, rad (half the peak-to-peak), and its standard uncertainty.
    pub amplitude: f64,
    pub amplitude_sigma: f64,
    /// The phase at `phi_ref`, rad in (−π, π], and its standard uncertainty.
    pub phase: f64,
    pub phase_sigma: f64,
    /// The probability that noise alone gives, somewhere in the searched band, a line at least
    /// as strong: an upper bound (`README.md`, « Significance »).
    pub false_alarm: f64,
    /// Not resolved: the data hold another line closer than [`Lines::resolution`], fitted with
    /// this one and not reported. The parameters are those of the stronger of the two, and
    /// describe neither line alone.
    pub unresolved: bool,
}

/// The result of a search.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    /// The significant lines inside [`Lines::reported`], by increasing k.
    pub lines: Vec<Line>,
    /// The angle the lines' phases refer to, rad: the weighted mean of the samples' φ, where a
    /// line's phase and its wavenumber are uncorrelated.
    pub phi_ref: f64,
    /// The resolution in k, cycles per motor turn: 2π over the span of φ. Two lines closer than it
    /// are not separated.
    pub resolution: f64,
    /// The highest k the sampling of φ lets one see, cycles per motor turn: π over the median gap
    /// between successive distinct φ. Above it a line folds (aliases).
    pub alias_limit: f64,
    /// The band scanned, cycles per motor turn: the caller's, from one resolution up (a line of
    /// longer period than the span is not searched). Its width is what the false-alarm
    /// probabilities pay for.
    pub searched: Band,
    /// The band whose lines are reported, cycles per motor turn: the caller's, cut to
    /// `[2·resolution, alias_limit]`.
    pub reported: Band,
    /// Significant lines found below `reported` (fewer than two cycles over the span, not told
    /// from the trend): fitted, so that they leak nowhere, and not reported.
    pub too_long: usize,
    /// Significant lines found above `alias_limit`: fitted, so that they do not fold into the
    /// band, and not reported, since the sampling does not tell them from their aliases.
    pub folded: usize,
    /// The residual's dispersion over the σ given, after the fit: 1 if the σ are right.
    pub sigma_scale: f64,
    /// The search stopped at its bound ([`MAX_LINES`], or one more line would leave the fit no
    /// degree of freedom): weaker lines may remain.
    pub capped: bool,
}

/// What a sample's non-finite value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Phi,
    Y,
    Sigma,
}

/// Why a search is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// Fewer samples than the parameters of the trend and one line, plus one.
    TooFewSamples { got: usize, needed: usize },
    /// A NaN or an infinity.
    NonFinite { index: usize, field: Field },
    /// σ ≤ 0.
    NonPositiveSigma { index: usize },
    /// Fewer distinct φ than the trend's parameters: a constant φ among them.
    TooFewDistinctPhi { got: usize, needed: usize },
    /// The band is empty, not finite, or does not lie above 0 (`min` > 0, `min` < `max`).
    InvalidBand { min: f64, max: f64 },
    /// The false-alarm level is not in (0, 1).
    InvalidFalseAlarm { value: f64 },
    /// The band does not meet what these data can report, `[2·resolution, alias_limit]`.
    BandNotObservable { resolution: f64, alias_limit: f64 },
    /// The scan would need a mesh of `needed` points, more than [`MAX_MESH`].
    MeshTooLarge { needed: f64 },
    /// The trend's least squares are singular: the weights leave too few distinct φ.
    Degenerate,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::TooFewSamples { got, needed } => {
                write!(f, "{got} samples, at least {needed} needed")
            }
            Error::NonFinite { index, field } => {
                write!(f, "sample {index}: {field:?} is not finite")
            }
            Error::NonPositiveSigma { index } => write!(f, "sample {index}: sigma is not > 0"),
            Error::TooFewDistinctPhi { got, needed } => {
                write!(f, "{got} distinct phi, at least {needed} needed")
            }
            Error::InvalidBand { min, max } => {
                write!(f, "band [{min}, {max}] is not a band of k > 0")
            }
            Error::InvalidFalseAlarm { value } => {
                write!(f, "false-alarm level {value} is not in (0, 1)")
            }
            Error::BandNotObservable {
                resolution,
                alias_limit,
            } => write!(
                f,
                "the band does not meet what the data can report: from twice the resolution \
                 {resolution} to the alias limit {alias_limit}, cycles per turn"
            ),
            Error::MeshTooLarge { needed } => {
                write!(
                    f,
                    "the scan needs a mesh of {needed} points, more than {MAX_MESH}"
                )
            }
            Error::Degenerate => write!(f, "the trend's least squares are singular"),
        }
    }
}

impl std::error::Error for Error {}

/// Searches the lines of `samples` in `band` (cycles per motor turn), a line being kept when its
/// false-alarm probability is at most `false_alarm`.
///
/// The samples need no order; φ may run back and forth, stop, leave gaps. A quadratic trend in φ
/// is fitted with the lines, so that a slow drift does not make a low line.
pub fn search(samples: &[Sample], band: Band, false_alarm: f64) -> Result<Lines, Error> {
    let geometry = Geometry::of(samples, band, false_alarm)?;
    let (data, scale) = prepare(samples, &geometry);
    let Geometry {
        resolution,
        alias_limit,
        searched,
        reported,
        mesh,
        h,
        ..
    } = geometry;
    let n = samples.len();
    let k_range = (searched.min, searched.max);
    // The fit lets a line's k go below the scan, down to a quarter cycle over the span: a line
    // longer than the data, which the scan proposes where its remainder peaks (about 1.4
    // resolution), is then fitted with its own shape and leaves no remainder to leak above.
    let fit_range = (band.min.max(resolution / LONGEST), searched.max);
    let mut scan =
        scan::Scan::new(&data, searched.min, searched.max, mesh, h).ok_or(Error::Degenerate)?;
    let spread = (data
        .w
        .iter()
        .zip(&data.v)
        .map(|(w, v)| w * v * v)
        .sum::<f64>()
        / data.w.iter().sum::<f64>())
    .sqrt();
    let look = fap::Band {
        width_times_spread: (searched.max - searched.min) * spread,
    };

    let mut model = Model {
        trend: [0.0; TREND],
        waves: Vec::with_capacity(MAX_LINES),
    };
    fit::refine(&data, &mut model, fit_range);
    let mut r = vec![0.0; n];
    let mut capped = true;
    // Each pass adds a line or ends the search.
    for _ in 0..=MAX_LINES {
        let params = TREND + LINE * (model.waves.len() + 1);
        if model.waves.len() == MAX_LINES || n <= params {
            break;
        }
        let chi2 = fit::residual(&data, &model, &mut r);
        scan.residual(&data, &r);
        let best = Basis::new(&data, &model).and_then(|mut basis| {
            scan.candidates(band.min <= resolution)
                .into_iter()
                .filter_map(|m| peak(&mut basis, &data, &r, scan.k(m), scan.dk, k_range))
                .fold(None, stronger)
        });
        let nu = (n - params) as f64;
        let significant = best.is_some_and(|b| {
            look.false_alarm(statistic(b.gain, chi2 - b.gain, nu), nu) <= false_alarm
        });
        let Some(best) = best.filter(|_| significant) else {
            capped = false;
            break;
        };
        model.waves.push(Wave {
            a: best.a,
            b: best.b,
            k: best.k,
            split: false,
        });
        fit::refine(&data, &mut model, fit_range);
    }

    let (mut fitted, sigma_scale) = finish(
        &data,
        &mut model,
        &look,
        false_alarm,
        fit_range,
        reported.min,
        resolution,
    )?;
    fitted.sort_by(|a, b| a.k.total_cmp(&b.k));
    let mut lines = Vec::with_capacity(fitted.len());
    let (mut too_long, mut folded) = (0, 0);
    for mut line in clusters(&fitted, resolution) {
        if line.k < reported.min {
            too_long += 1;
        } else if line.k > reported.max {
            folded += 1;
        } else {
            line.amplitude *= scale.y;
            line.amplitude_sigma *= scale.y;
            lines.push(line);
        }
    }
    Ok(Lines {
        lines,
        phi_ref: scale.phi_ref,
        resolution,
        alias_limit,
        searched,
        reported,
        too_long,
        folded,
        sigma_scale: sigma_scale * scale.y / scale.sigma_min,
        capped,
    })
}

/// What the samples allow, decided before any computation on them.
struct Geometry {
    phi_min: f64,
    span: f64,
    resolution: f64,
    alias_limit: f64,
    searched: Band,
    reported: Band,
    mesh: usize,
    h: f64,
}

impl Geometry {
    fn of(samples: &[Sample], band: Band, false_alarm: f64) -> Result<Geometry, Error> {
        if !(band.min > 0.0 && band.min < band.max && band.max.is_finite()) {
            return Err(Error::InvalidBand {
                min: band.min,
                max: band.max,
            });
        }
        if !(false_alarm > 0.0 && false_alarm < 1.0) {
            return Err(Error::InvalidFalseAlarm { value: false_alarm });
        }
        let needed = TREND + LINE + 1;
        if samples.len() < needed {
            return Err(Error::TooFewSamples {
                got: samples.len(),
                needed,
            });
        }
        for (index, s) in samples.iter().enumerate() {
            let field = if !s.phi.is_finite() {
                Some(Field::Phi)
            } else if !s.y.is_finite() {
                Some(Field::Y)
            } else if !s.sigma.is_finite() {
                Some(Field::Sigma)
            } else {
                None
            };
            if let Some(field) = field {
                return Err(Error::NonFinite { index, field });
            }
            if s.sigma <= 0.0 {
                return Err(Error::NonPositiveSigma { index });
            }
        }
        let mut phi: Vec<f64> = samples.iter().map(|s| s.phi).collect();
        phi.sort_by(f64::total_cmp);
        let mut gaps: Vec<f64> = phi
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| *g > 0.0)
            .collect();
        if gaps.len() + 1 < TREND {
            return Err(Error::TooFewDistinctPhi {
                got: gaps.len() + 1,
                needed: TREND,
            });
        }
        gaps.sort_by(f64::total_cmp);
        let median_gap = gaps[gaps.len() / 2];
        let phi_min = phi[0];
        let span = phi[phi.len() - 1] - phi_min;
        let resolution = 2.0 * PI / span;
        let alias_limit = PI / median_gap;
        let reported = Band {
            min: band.min.max(MIN_CYCLES * resolution),
            max: band.max.min(alias_limit),
        };
        if reported.min.partial_cmp(&reported.max) != Some(std::cmp::Ordering::Less) {
            return Err(Error::BandNotObservable {
                resolution,
                alias_limit,
            });
        }
        let searched = Band {
            min: band.min.max(resolution),
            max: band.max,
        };
        // The mesh's Nyquist is 4 times the band's top, so that the scan's 2k sums sit at half of
        // it; its length makes the grid's step the resolution over OVERSAMPLE (or finer: a power
        // of two).
        let h = PI / (4.0 * searched.max);
        let needed = OVERSAMPLE * span / h;
        if needed.is_nan() || needed > MAX_MESH as f64 {
            return Err(Error::MeshTooLarge { needed });
        }
        let mesh = (needed.ceil() as usize).next_power_of_two().max(64);
        if mesh > MAX_MESH {
            return Err(Error::MeshTooLarge { needed });
        }
        Ok(Geometry {
            phi_min,
            span,
            resolution,
            alias_limit,
            searched,
            reported,
            mesh,
            h,
        })
    }
}

/// The scales that take the samples to [`Data`] and back.
struct Scale {
    /// The largest |y| (1 if all are 0): the residual is fitted divided by it.
    y: f64,
    /// The smallest σ: the weights are (σ_min/σ)².
    sigma_min: f64,
    phi_ref: f64,
}

fn prepare(samples: &[Sample], g: &Geometry) -> (Data, Scale) {
    let y_max = samples.iter().map(|s| s.y.abs()).fold(0.0, f64::max);
    let y = if y_max > 0.0 { y_max } else { 1.0 };
    let sigma_min = samples
        .iter()
        .map(|s| s.sigma)
        .fold(f64::INFINITY, f64::min);
    let w: Vec<f64> = samples
        .iter()
        .map(|s| (sigma_min / s.sigma).powi(2))
        .collect();
    let u: Vec<f64> = samples.iter().map(|s| s.phi - g.phi_min).collect();
    let w_sum: f64 = w.iter().sum();
    let u_ref = w.iter().zip(&u).map(|(w, u)| w * u).sum::<f64>() / w_sum;
    let data = Data {
        v: u.iter().map(|u| u - u_ref).collect(),
        s: u.iter().map(|u| 2.0 * u / g.span - 1.0).collect(),
        y: samples.iter().map(|s| s.y / y).collect(),
        w,
        u,
    };
    let scale = Scale {
        y,
        sigma_min,
        phi_ref: g.phi_min + u_ref,
    };
    (data, scale)
}

/// The F statistic of a gain in χ², the rest of χ² having `nu` degrees of freedom.
fn statistic(gain: f64, rest: f64, nu: f64) -> f64 {
    if gain.is_nan() || gain <= 0.0 {
        0.0
    } else if rest > 0.0 {
        0.5 * gain / (rest / nu)
    } else {
        f64::INFINITY
    }
}

fn stronger(best: Option<Trial>, t: Trial) -> Option<Trial> {
    match best {
        Some(b) if b.gain >= t.gain => Some(b),
        _ => Some(t),
    }
}

/// The exact gain at a candidate of the scan: at the grid point `k` and its two neighbours (`dk`
/// apart), then at the vertex of the parabola through them; the highest of the four, inside
/// `k_range`. The grid oversamples the resolution four times at least, so the peak is a parabola
/// there to a few hundredths of a grid step; the joint fit refines k further.
fn peak(
    basis: &mut Basis,
    data: &Data,
    r: &[f64],
    k: f64,
    dk: f64,
    k_range: (f64, f64),
) -> Option<Trial> {
    let mut eval = |k: f64| {
        if k >= k_range.0 && k <= k_range.1 {
            basis.trial(data, r, k)
        } else {
            None
        }
    };
    let gain = |t: &Option<Trial>| t.map_or(0.0, |t| t.gain);
    let (left, mid, right) = (eval(k - dk), eval(k), eval(k + dk));
    let (gl, gm, gr) = (gain(&left), gain(&mid), gain(&right));
    let curvature = gl - 2.0 * gm + gr;
    let vertex = if curvature < 0.0 {
        eval(k + 0.5 * dk * ((gl - gr) / curvature).clamp(-1.0, 1.0))
    } else {
        None
    };
    [left, mid, right, vertex]
        .into_iter()
        .flatten()
        .fold(None, stronger)
}

/// The final fit: its covariance, each line's significance, the lines over the level removed one
/// at a time (the least significant first) and the rest refitted. Returns the lines in the fit's
/// units (amplitudes over the scale of y) and the residual's dispersion over the weights.
fn finish(
    data: &Data,
    model: &mut Model,
    look: &fap::Band,
    false_alarm: f64,
    k_range: (f64, f64),
    floor: f64,
    resolution: f64,
) -> Result<(Vec<Line>, f64), Error> {
    let n = data.len();
    // Each turn but the last removes a line.
    for _ in 0..=MAX_LINES {
        let Some((inv, chi2)) = fit::covariance(data, model) else {
            // Singular to the precision of the sums: a line longer than the data that the trend
            // absorbs, which goes first; else two lines too close to be told apart, the weaker
            // of the closest pair goes.
            let longest = (0..model.waves.len())
                .filter(|&i| model.waves[i].k < floor)
                .min_by(|&i, &j| model.waves[i].k.total_cmp(&model.waves[j].k));
            let pair = || {
                let (drop, keep) = weaker_of_closest(&model.waves)?;
                Some((drop, Some(keep)))
            };
            let only = || (model.waves.len() == 1).then_some((0, None));
            let Some((drop, keep)) = longest.map(|i| (i, None)).or_else(pair).or_else(only) else {
                return Err(Error::Degenerate);
            };
            if let Some(keep) = keep {
                // The kept line stands for the pair the fit could not hold.
                model.waves[keep].split = true;
            }
            model.waves.remove(drop);
            fit::refine(data, model, k_range);
            continue;
        };
        let p = model.params();
        let nu = (n - p) as f64;
        let s2 = chi2 / nu;
        let lines: Vec<Line> = model
            .waves
            .iter()
            .enumerate()
            .map(|(l, w)| describe(w, &inv, p, TREND + LINE * l, s2, look, nu))
            .collect();
        // A line below the floor is the trend's companion, there to absorb what is longer than the
        // data: its coefficients trade with the trend's and with its own k, its Wald statistic
        // says little, and it is not pruned on it (it was significant when the scan found it).
        // Nor is a line of a pair closer than the resolution: the two trade their coefficients,
        // each alone looks insignificant, and the pair was significant when it was found.
        let paired = |i: usize| {
            lines
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && (o.k - lines[i].k).abs() < resolution)
        };
        let worst = (0..lines.len())
            .filter(|&i| lines[i].k >= floor && !paired(i))
            .max_by(|&i, &j| lines[i].false_alarm.total_cmp(&lines[j].false_alarm));
        match worst {
            Some(worst) if lines[worst].false_alarm > false_alarm => {
                model.waves.remove(worst);
                fit::refine(data, model, k_range);
            }
            _ => return Ok((lines, s2.sqrt())),
        }
    }
    Err(Error::Degenerate)
}

/// The indices of the weaker and the stronger of the two lines closest in k.
fn weaker_of_closest(waves: &[Wave]) -> Option<(usize, usize)> {
    let mut order: Vec<usize> = (0..waves.len()).collect();
    order.sort_by(|&i, &j| waves[i].k.total_cmp(&waves[j].k));
    let closest = order
        .windows(2)
        .min_by(|a, b| {
            let gap = |p: &[usize]| waves[p[1]].k - waves[p[0]].k;
            gap(a).total_cmp(&gap(b))
        })
        .map(|p| (p[0], p[1]));
    match closest {
        Some((i, j)) if waves[i].amplitude() < waves[j].amplitude() => Some((i, j)),
        Some((i, j)) => Some((j, i)),
        None => None,
    }
}

/// The lines, sorted by k, grouped where successive ones are closer than the resolution: each
/// group is reported as its strongest line, marked unresolved when the group holds more than one
/// (or when its one line already stands for a pair, `Wave::split`).
fn clusters(sorted: &[Line], resolution: f64) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(sorted.len());
    let mut last_k = f64::NEG_INFINITY;
    for line in sorted {
        let joins = line.k - last_k < resolution;
        last_k = line.k;
        match out.last_mut() {
            Some(group) if joins => {
                if line.amplitude > group.amplitude {
                    *group = *line;
                }
                group.unresolved = true;
            }
            _ => out.push(*line),
        }
    }
    out
}

/// A fitted line, its uncertainties from the covariance `s2·inv` (p×p), its significance by its
/// Wald statistic: the gain in χ² its two coefficients bring, `θᵀ·V⁻¹·θ`.
fn describe(
    w: &Wave,
    inv: &[f64],
    p: usize,
    at: usize,
    s2: f64,
    look: &fap::Band,
    nu: f64,
) -> Line {
    let (vaa, vab, vbb) = (
        inv[at * p + at],
        inv[at * p + at + 1],
        inv[(at + 1) * p + at + 1],
    );
    let vkk = inv[(at + 2) * p + at + 2];
    let det = vaa * vbb - vab * vab;
    let (a, b) = (w.a, w.b);
    let gain = if det > 0.0 {
        (vbb * a * a - 2.0 * vab * a * b + vaa * b * b) / det
    } else {
        0.0
    };
    let z = if s2 > 0.0 {
        0.5 * gain / s2
    } else if gain > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    let amplitude = w.amplitude();
    let (caa, cab, cbb) = (s2 * vaa, s2 * vab, s2 * vbb);
    let a2 = amplitude * amplitude;
    let var_amplitude = (a * a * caa + 2.0 * a * b * cab + b * b * cbb) / a2;
    let var_phase = (b * b * caa - 2.0 * a * b * cab + a * a * cbb) / (a2 * a2);
    Line {
        k: w.k,
        k_sigma: (s2 * vkk).max(0.0).sqrt(),
        amplitude,
        amplitude_sigma: var_amplitude.max(0.0).sqrt(),
        // A·sin(kv + ψ) = A·sin ψ·cos kv + A·cos ψ·sin kv: a = A·sin ψ, b = A·cos ψ.
        phase: a.atan2(b),
        phase_sigma: var_phase.max(0.0).sqrt(),
        false_alarm: look.false_alarm(z, nu),
        unresolved: w.split,
    }
}
