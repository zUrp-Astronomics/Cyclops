// SOURCE: cyclops — 4_Firmware/exposure/src/lib.rs, the adaptive exposure policy
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The adaptive exposure policy of Cyclops's measurement — a brick of the kernel (ring 0).
//!
//! It receives what a measured frame held — its pose and gain, the SNR of each usable star, the
//! number of saturated stars, the sky background — and proposes the pose and the gain of the
//! frames to come, with a [`State`] that says why. It never talks to a camera: ring 2 applies the
//! proposal. It starts at 0.1 s (spec, § La mesure: « Elle part de 100 ms et monte jusqu'à avoir
//! assez d'étoiles »), climbs while stars are missing, backs off on saturation and on a rising
//! background, comes down when the stars are plentiful, and does not pump between two settings.
//!
//! Units: poses in seconds; gains as linear factors (dimensionless); the background as a fraction
//! of the range from the black level to saturation (dimensionless); SNRs dimensionless; counts in
//! stars. The rules, their reasons and what each test proves are in the crate's `README.md`.
//!
//! The policy is pure: [`Policy::observe`] depends only on the frame given and on the frames
//! observed before; it reads no clock (time is counted in frames), allocates nothing (the ladder
//! is built by [`Policy::new`]), and refuses an invalid input with an [`Error`], its state
//! untouched.

mod ladder;

use std::fmt;

use ladder::Rung;

/// The pose the policy starts at, without history: 0.1 s, or the nearest the camera and the
/// cadence admit (spec, § La mesure, [H 2026-10-18]).
pub const START_EXPOSURE: f64 = 0.1;

/// The ratio of brightness t·g between two rungs of the ladder: √2, half a stop.
pub const RUNG_RATIO: f64 = std::f64::consts::SQRT_2;

/// The most rungs a single proposal climbs (4 rungs: ×4 in brightness, two stops).
pub const MAX_CLIMB: usize = 4;

/// A climb may only reach a rung whose predicted background is at most this share of the
/// camera's `background_max`; a back-off on the background lands at or below it. The band
/// between it and `background_max` is the hysteresis of the background.
pub const BACKGROUND_CLIMB: f64 = 0.8;

/// The first length of a hold, in frames: after a climb, no descent; after a back-off on
/// saturated stars, no climb to the rung that saturated.
pub const HOLD_FIRST: u64 = 8;

/// The longest hold, in frames. A reversal doubles a hold up to it.
pub const HOLD_LONGEST: u64 = 1024;

/// The frames without a reversal after which a hold is halved, down to [`HOLD_FIRST`].
pub const HOLD_DECAY: u64 = 4 * HOLD_LONGEST;

/// The most rungs a ladder may have; a camera whose ranges need more is refused.
pub const MAX_RUNGS: usize = 256;

/// What the camera admits, declared by ring 2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The shortest pose, s.
    pub exposure_min: f64,
    /// The longest pose, s.
    pub exposure_max: f64,
    /// The lowest analogue gain, as a linear factor (dimensionless).
    pub gain_min: f64,
    /// The highest analogue gain, as a linear factor (dimensionless).
    pub gain_max: f64,
    /// The highest sky background the sensor takes while staying linear and leaving the stars
    /// their headroom: a fraction of the range from the black level to saturation, in (0, 1].
    pub background_max: f64,
}

/// What the measurement needs, declared by ring 2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    /// The longest pose the cadence admits, s (the relative measurement at 5-10 Hz does not take a
    /// pose of 2 s). The ladder's ceiling is the shorter of it and the camera's maximum.
    pub exposure_max: f64,
    /// The number of usable stars aimed at.
    pub stars: u32,
    /// The number of usable stars below which the measurement is useless (≤ `stars`).
    pub stars_min: u32,
    /// The SNR from which the extraction counts a star usable (dimensionless, > 0): the SNR of
    /// every star a frame reports is at least this.
    pub snr_threshold: f64,
    /// The most saturated stars a frame may hold without the policy backing off.
    pub saturated_max: u32,
}

/// What a measured frame held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame<'a> {
    /// The pose the frame was actually taken with, s.
    pub exposure: f64,
    /// The analogue gain the frame was actually taken with, linear factor.
    pub gain: f64,
    /// The SNR of each usable star found (dimensionless); their number is the count of usable
    /// stars. A saturated star is not a usable one.
    pub snr: &'a [f64],
    /// The number of saturated stars.
    pub saturated: u32,
    /// The sky background: its level above the black level, as a fraction of the range from the
    /// black level to saturation, in [0, 1] (1: clipped).
    pub background: f64,
}

/// A pose and a gain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    /// The pose, s.
    pub exposure: f64,
    /// The analogue gain, linear factor.
    pub gain: f64,
}

/// Why the setting is too bright.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Excess {
    /// More saturated stars than `saturated_max`.
    SaturatedStars,
    /// A background above `background_max`.
    Background,
}

/// What stops the policy from climbing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// The top of the ladder: the ceiling's pose and the highest gain.
    Top,
    /// The next rung saturated stars a short while ago, and its hold is not over.
    SaturatedStars,
    /// The next rung would bring the background above [`BACKGROUND_CLIMB`] × `background_max`.
    Background,
}

/// Why the policy proposes what it proposes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// « Monte »: fewer usable stars than aimed at; the proposal is brighter.
    Rising,
    /// « Stable »: nothing in the frame calls for a move; the proposal is the last one (the
    /// frame's own rung on the first frame).
    Stable,
    /// « Redescend »: the stars are plentiful enough that a darker rung still keeps the aim, as
    /// predicted from their SNR; the proposal is darker.
    Lowering,
    /// « Recule sur saturation »: the proposal is darker because of the excess said. At the
    /// bottom of the ladder the proposal is the bottom.
    BackingOff(Excess),
    /// « Au plafond, étoiles insuffisantes »: fewer usable stars than aimed at, and the limit
    /// said forbids a brighter rung; the proposal is the frame's rung, or the rung under the one
    /// that saturated if the frame is above it. `starved`: fewer than `stars_min`, the
    /// measurement is useless.
    Ceiling { limit: Limit, starved: bool },
}

/// The policy's answer to a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proposal {
    /// The setting proposed for the frames to come: a rung of the ladder.
    pub setting: Setting,
    /// Why.
    pub state: State,
}

/// A quantity that must be a finite number greater than zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    CameraExposureMin,
    CameraExposureMax,
    CameraGainMin,
    CameraGainMax,
    NeedExposureMax,
    NeedSnrThreshold,
    FrameExposure,
    FrameGain,
}

/// Why an input is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// The quantity is not a finite number greater than zero (NaN, infinite, zero, negative).
    NotPositive(Quantity, f64),
    /// The camera's shortest pose is longer than its longest.
    ExposureBoundsInverted { min: f64, max: f64 },
    /// The camera's lowest gain is higher than its highest.
    GainBoundsInverted { min: f64, max: f64 },
    /// The camera's `background_max` is not in (0, 1].
    BackgroundMaxOutOfRange(f64),
    /// The cadence's longest pose is shorter than the camera's shortest.
    CadenceBelowCameraMinimum { cadence: f64, camera: f64 },
    /// No star is aimed at (`stars` is 0).
    NoStarsAimed,
    /// `stars_min` is above `stars`.
    StarsMinAboveAim { stars_min: u32, stars: u32 },
    /// The ranges of the camera need more than [`MAX_RUNGS`] rungs.
    LadderTooLong,
    /// The SNR of the star at `index` is not finite.
    SnrNotFinite { index: usize, snr: f64 },
    /// The SNR of the star at `index` is below the threshold: it is not a usable star.
    SnrBelowThreshold {
        index: usize,
        snr: f64,
        threshold: f64,
    },
    /// The frame's background is not in [0, 1] (NaN included).
    BackgroundOutOfRange(f64),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotPositive(what, value) => {
                write!(f, "{what:?} must be a finite number > 0, got {value}")
            }
            Error::ExposureBoundsInverted { min, max } => {
                write!(
                    f,
                    "the camera's shortest pose {min} s is longer than its longest {max} s"
                )
            }
            Error::GainBoundsInverted { min, max } => {
                write!(
                    f,
                    "the camera's lowest gain {min} is above its highest {max}"
                )
            }
            Error::BackgroundMaxOutOfRange(value) => {
                write!(f, "background_max must be in (0, 1], got {value}")
            }
            Error::CadenceBelowCameraMinimum { cadence, camera } => write!(
                f,
                "the cadence's longest pose {cadence} s is below the camera's shortest {camera} s"
            ),
            Error::NoStarsAimed => write!(f, "the number of stars aimed at is 0"),
            Error::StarsMinAboveAim { stars_min, stars } => {
                write!(
                    f,
                    "stars_min {stars_min} is above the number aimed at {stars}"
                )
            }
            Error::LadderTooLong => {
                write!(f, "the camera's ranges need more than {MAX_RUNGS} rungs")
            }
            Error::SnrNotFinite { index, snr } => {
                write!(f, "the SNR of star {index} is not finite: {snr}")
            }
            Error::SnrBelowThreshold {
                index,
                snr,
                threshold,
            } => write!(
                f,
                "the SNR of star {index}, {snr}, is below the usable threshold {threshold}"
            ),
            Error::BackgroundOutOfRange(value) => {
                write!(f, "the background must be in [0, 1], got {value}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// A hold: for `len` frames after it is armed, a move is forbidden. A reversal doubles `len`, up
/// to [`HOLD_LONGEST`]; [`HOLD_DECAY`] frames without an arming halve it, down to
/// [`HOLD_FIRST`].
#[derive(Clone, Copy, Debug)]
struct Hold {
    len: u64,
    /// The first frame index the hold no longer covers.
    until: u64,
    /// The frame index of the last arming or halving.
    since: u64,
}

impl Hold {
    const fn new() -> Hold {
        Hold {
            len: HOLD_FIRST,
            until: 0,
            since: 0,
        }
    }

    fn active(&self, now: u64) -> bool {
        now < self.until
    }

    fn arm(&mut self, now: u64, reversal: bool) {
        if reversal {
            self.len = (self.len * 2).min(HOLD_LONGEST);
        }
        self.until = now.saturating_add(1).saturating_add(self.len);
        self.since = now;
    }

    fn decay(&mut self, now: u64) {
        if now - self.since >= HOLD_DECAY {
            self.len = (self.len / 2).max(HOLD_FIRST);
            self.since = now;
        }
    }
}

/// The adaptive exposure policy of one camera.
#[derive(Clone, Debug)]
pub struct Policy {
    rungs: Vec<Rung>,
    start: usize,
    background_max: f64,
    stars: usize,
    stars_min: usize,
    snr_threshold: f64,
    saturated_max: u32,
    /// A darker rung is proposed only if the stars predicted there are at least this many:
    /// `stars` + 2·√`stars`.
    lower_at: f64,
    /// The index of the next frame.
    now: u64,
    /// No descent while it is active; armed by each climb, doubled when a climb follows a
    /// descent.
    descent: Hold,
    /// The last vertical move was a descent, and no climb followed it yet.
    descended: bool,
    /// No climb to `cap` or above while it is active; armed by each back-off on saturated stars,
    /// doubled when the back-off follows a climb.
    climb: Hold,
    cap: usize,
    /// The last vertical move was a climb, and no back-off followed it yet.
    rose: bool,
    /// The rung of the last proposal, once there is one.
    last: Option<usize>,
}

impl Policy {
    /// Builds the policy of a camera for a need: validates them and builds the ladder of
    /// settings — the only allocation, whose size is known here.
    pub fn new(camera: Camera, need: Need) -> Result<Policy, Error> {
        positive(Quantity::CameraExposureMin, camera.exposure_min)?;
        positive(Quantity::CameraExposureMax, camera.exposure_max)?;
        positive(Quantity::CameraGainMin, camera.gain_min)?;
        positive(Quantity::CameraGainMax, camera.gain_max)?;
        positive(Quantity::NeedExposureMax, need.exposure_max)?;
        positive(Quantity::NeedSnrThreshold, need.snr_threshold)?;
        if camera.exposure_min > camera.exposure_max {
            return Err(Error::ExposureBoundsInverted {
                min: camera.exposure_min,
                max: camera.exposure_max,
            });
        }
        if camera.gain_min > camera.gain_max {
            return Err(Error::GainBoundsInverted {
                min: camera.gain_min,
                max: camera.gain_max,
            });
        }
        if !(camera.background_max > 0.0 && camera.background_max <= 1.0) {
            return Err(Error::BackgroundMaxOutOfRange(camera.background_max));
        }
        if need.exposure_max < camera.exposure_min {
            return Err(Error::CadenceBelowCameraMinimum {
                cadence: need.exposure_max,
                camera: camera.exposure_min,
            });
        }
        if need.stars == 0 {
            return Err(Error::NoStarsAimed);
        }
        if need.stars_min > need.stars {
            return Err(Error::StarsMinAboveAim {
                stars_min: need.stars_min,
                stars: need.stars,
            });
        }
        let rungs = ladder::build(&camera, &need)?;
        let start = ladder::nearest(&rungs, START_EXPOSURE.ln() + camera.gain_min.ln());
        let stars = f64::from(need.stars);
        Ok(Policy {
            rungs,
            start,
            background_max: camera.background_max,
            stars: need.stars as usize,
            stars_min: need.stars_min as usize,
            snr_threshold: need.snr_threshold,
            saturated_max: need.saturated_max,
            lower_at: stars + 2.0 * stars.sqrt(),
            now: 0,
            descent: Hold::new(),
            descended: false,
            climb: Hold::new(),
            cap: 0,
            rose: false,
            last: None,
        })
    }

    /// The setting to start with, without history: 0.1 s at the lowest gain, or the pose nearest
    /// it that the camera and the cadence admit.
    pub fn initial(&self) -> Setting {
        self.rungs[self.start].setting
    }

    /// The settings the policy may propose, from the darkest to the brightest: the poses up to
    /// the ceiling at the lowest gain, then the gains at the ceiling's pose.
    pub fn ladder(&self) -> impl ExactSizeIterator<Item = Setting> + '_ {
        self.rungs.iter().map(|rung| rung.setting)
    }

    /// Takes what a measured frame held and proposes the setting of the frames to come.
    ///
    /// The frame is judged on its own setting, not on the last proposal. A frame taken before
    /// ring 2 applied the last proposal does not undo it: a move in the same direction keeps the
    /// further of the two, and a frame that calls for no move keeps it. An invalid frame is
    /// refused and leaves the policy as it was.
    pub fn observe(&mut self, frame: &Frame<'_>) -> Result<Proposal, Error> {
        self.validate(frame)?;
        let now = self.now;
        self.now = now.saturating_add(1);
        self.descent.decay(now);
        self.climb.decay(now);

        let ln_frame = frame.exposure.ln() + frame.gain.ln();
        let at = ladder::nearest(&self.rungs, ln_frame);
        let found = frame.snr.len();

        // 1. The background, first: on a frame near white the stars are not even found, and the
        //    count of stars says nothing.
        //    A back-off goes at least as far down as the descent of step 4 would (the stars kept).
        if frame.background > self.background_max {
            let to = self
                .brightest_under_background(frame, ln_frame, at)
                .unwrap_or(0);
            let to = self.back_off(frame, now, at, to);
            return Ok(self.answer(to, State::BackingOff(Excess::Background)));
        }

        // 2. The saturated stars: one rung down, no climb back to this rung for a hold.
        if frame.saturated > self.saturated_max {
            self.climb.arm(now, self.rose);
            self.cap = at;
            let to = self.back_off(frame, now, at, at.saturating_sub(1));
            return Ok(self.answer(to, State::BackingOff(Excess::SaturatedStars)));
        }

        // 3. Too few stars: climb, as far as the limits allow.
        if found < self.stars {
            let top = self.rungs.len() - 1;
            // The brightest rung each limit admits; `None`: not even the bottom.
            let by_hold = if self.climb.active(now) {
                self.cap.checked_sub(1)
            } else {
                Some(top)
            };
            let by_background = self.brightest_under_background(frame, ln_frame, top + 1);
            // The limit that forbids the next rung, if one does: the top, the hold, the
            // background, in that order.
            let next = at + 1;
            let blocked = if at >= top {
                Some(Limit::Top)
            } else if by_hold.is_none_or(|rung| rung < next) {
                Some(Limit::SaturatedStars)
            } else if by_background.is_none_or(|rung| rung < next) {
                Some(Limit::Background)
            } else {
                None
            };
            if let Some(limit) = blocked {
                let state = State::Ceiling {
                    limit,
                    starved: found < self.stars_min,
                };
                // A frame taken before ring 2 applied a back-off — above the rung that
                // saturated, or above the last proposal — does not bring it back.
                let to = self.darkest(at, by_hold.map_or(0, |rung| rung.min(at)));
                return Ok(self.answer(to, state));
            }
            let allowed = by_hold.unwrap_or(0).min(by_background.unwrap_or(0));
            // A climb already proposed further, from a frame taken before it applied, stands.
            let to = self
                .climb_target(ln_frame, at, found)
                .max(self.last.filter(|&last| last > at).unwrap_or(0))
                .min(allowed);
            self.descent.arm(now, self.descended);
            self.descended = false;
            self.rose = true;
            return Ok(self.answer(to, State::Rising));
        }

        // 4. Enough stars: come down while the stars predicted below keep the aim with margin.
        let to = self.darkest(at, self.lowest_keeping_aim(frame, now, at));
        if to < at {
            self.descended = true;
            self.rose = false;
            return Ok(self.answer(to, State::Lowering));
        }
        // Nothing calls for a move: the last proposal stands. A frame taken before ring 2 applied
        // it does not undo it.
        Ok(self.answer(self.last.unwrap_or(at), State::Stable))
    }

    /// The rung of a back-off from `at` to `to`: `to`, or lower if the descent of step 4 goes
    /// further (it then counts as a descent for the holds).
    fn back_off(&mut self, frame: &Frame<'_>, now: u64, at: usize, to: usize) -> usize {
        self.rose = false;
        let lower = self.lowest_keeping_aim(frame, now, at);
        let to = if lower < to {
            self.descended = true;
            lower
        } else {
            to
        };
        self.darkest(at, to)
    }

    /// `to`, or the last proposal if it was darker than the frame's rung and darker than `to`: a
    /// darker move already proposed further, from a frame taken before it applied, stands.
    fn darkest(&self, at: usize, to: usize) -> usize {
        match self.last {
            Some(last) if last < at => to.min(last),
            _ => to,
        }
    }

    /// The darkest rung below `at` reached by descending one rung at a time while the stars
    /// predicted there are at least `stars` + 2·√`stars`; `at` if the frame has fewer stars than
    /// aimed at, if the descent hold is active, or if the rung just below fails.
    fn lowest_keeping_aim(&self, frame: &Frame<'_>, now: u64, at: usize) -> usize {
        let mut to = at;
        if frame.snr.len() < self.stars || self.descent.active(now) {
            return to;
        }
        for rung in (0..at).rev() {
            if self.predicted(frame, rung) < self.lower_at {
                break;
            }
            to = rung;
        }
        to
    }

    fn answer(&mut self, rung: usize, state: State) -> Proposal {
        self.last = Some(rung);
        Proposal {
            setting: self.rungs[rung].setting,
            state,
        }
    }

    fn validate(&self, frame: &Frame<'_>) -> Result<(), Error> {
        positive(Quantity::FrameExposure, frame.exposure)?;
        positive(Quantity::FrameGain, frame.gain)?;
        if !(0.0..=1.0).contains(&frame.background) {
            return Err(Error::BackgroundOutOfRange(frame.background));
        }
        for (index, &snr) in frame.snr.iter().enumerate() {
            if !snr.is_finite() {
                return Err(Error::SnrNotFinite { index, snr });
            }
            if snr < self.snr_threshold {
                return Err(Error::SnrBelowThreshold {
                    index,
                    snr,
                    threshold: self.snr_threshold,
                });
            }
        }
        Ok(())
    }

    /// The brightest rung below `below` whose background, predicted linear in t·g from the
    /// frame's, is at most [`BACKGROUND_CLIMB`] × `background_max`; `None` if even the bottom's is
    /// above.
    fn brightest_under_background(
        &self,
        frame: &Frame<'_>,
        ln_frame: f64,
        below: usize,
    ) -> Option<usize> {
        let limit = BACKGROUND_CLIMB * self.background_max;
        (0..below).rev().find(|&rung| {
            frame.background * (self.rungs[rung].ln_brightness - ln_frame).exp() <= limit
        })
    }

    /// The rung a climb aims at: the darkest whose brightness reaches the frame's × aim / found
    /// (the count taken proportional to t·g), at least one rung up and at most [`MAX_CLIMB`]; with
    /// no star found, [`MAX_CLIMB`] rungs.
    fn climb_target(&self, ln_frame: f64, at: usize, found: usize) -> usize {
        let top = self.rungs.len() - 1;
        let furthest = (at + MAX_CLIMB).min(top);
        if found == 0 {
            return furthest;
        }
        let wanted = ln_frame + (self.stars as f64 / found as f64).ln();
        (at + 1..=furthest)
            .find(|&rung| self.rungs[rung].ln_brightness >= wanted)
            .unwrap_or(furthest)
    }

    /// The usable stars predicted at `rung` from the frame's: those whose SNR, scaled by
    /// min(1, t'/t) × min(1, g'/g), still reaches the threshold. That factor is a lower bound of
    /// the ratio of a star's SNR between the two settings, whatever the regime (README, « The
    /// prediction »): the count predicted is not above the count to expect.
    fn predicted(&self, frame: &Frame<'_>, rung: usize) -> f64 {
        let to = self.rungs[rung].setting;
        let scale = (to.exposure / frame.exposure).min(1.0) * (to.gain / frame.gain).min(1.0);
        frame
            .snr
            .iter()
            .filter(|&&snr| snr * scale >= self.snr_threshold)
            .count() as f64
    }
}

fn positive(what: Quantity, value: f64) -> Result<(), Error> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(Error::NotPositive(what, value))
    }
}
