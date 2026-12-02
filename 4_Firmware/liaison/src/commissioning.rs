//! **The reading of the commissioning** (`7_Docs/contrat-mise-en-service.md`, « MeS », § 3): what
//! the liaison keeps of the four points it reads on the board, and `done`, drawn from them. Only
//! the reading: the operation `mount.commission`, which writes them, comes with its code (MeS § 4).
//!
//! - **The hardware floor** (§ 2.1), `:GVb#` and `:GVB#`, read at the opening only: done for a TMC
//!   driver driven over SPI (1 to 4), impossible otherwise; the « TMC2160 » of a 240 that reads as
//!   a TMC2660 said by a warning.
//! - **The microsteps at 1/256** (§ 2.2), byte 14 of each motor of `:GXCS#`: done when both
//!   read 8.
//! - **The tracking compensation on both axes** (§ 2.3), byte 2 bits 4-5 of each `:GXAS#` of the
//!   session: done at 2; not applicable in alt-az (type 3 or 4).
//! - **The GNSS time** (§ 2.4): not applicable — `:GVB#` neither 240 nor 260, or the patch 0006
//!   not in the contract (§ 9, É3). Neither `:GXTP#` nor `:SXTP` is ever sent.
//!
//! A reading is applied to the points; each point whose status changes is returned, for the
//! event `commissioning_read` (§ 3.3). A failed reading leaves its points unread (§ 3.1). At the
//! loss of the session every point is unread again, and `done` unknown: the board may have
//! restarted, been flashed or reconfigured, and the next opening reads everything again.
//!
//! **The configuration of the motors** (`7_Docs/contrat-enregistrement.md` § 10, S1 and S2) comes
//! from the same `:GXCS#` as the microsteps, at the same date: one reading, two publications that
//! cannot part. It is absent until a reading succeeds in the session, and again from the loss of
//! the session; **a failed reading keeps it**, with the date of the last reading done well — a
//! reply corrupted on the line says nothing of the board, and an absence would open a hole in every
//! window of measure. Each value that a reading changes is returned per axis, for the event
//! `configuration_changed`; its first reading in the session is one, from nothing.

use cyclops_messages::liaison::{
    AxisConfiguration, Commissioning, Configuration, Done, GnssTimeRead, HardwareRead,
    MicrostepsRead, Point, PointStatus, ReadCause, TrackingCompensationRead, driver_name, warning,
    why,
};
use serde_json::{Map, Value, json};

/// The microsteps' exponent aimed at: 2⁸ = 256 microsteps a step (§ 2.2).
pub const MICROSTEPS: u8 = 8;
/// The tracking compensation aimed at, byte 2 bits 4-5: both axes, TC_BOTH (§ 2.3).
pub const BOTH_AXES: u8 = 2;

/// A reading of the points read apart from `:GXAS#`: each, read, failed, or not tried.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// `:GVb#`, `:GVB#`: the driver and the board; `Err` when an exchange failed.
    pub hardware: Option<Result<(i32, i32), ()>>,
    /// `:GXCS#`: motor 1 and motor 2, axis 1 then axis 2; `Err` when the exchange failed, its
    /// reply out of its form or its checksum wrong included (D4).
    pub configuration: Option<Result<[AxisConfiguration; 2], ()>>,
}

/// The variables of an axis of the configuration, in the order of the fiche (§ 5.5): the names of
/// the fields of [`AxisConfiguration`].
pub const VARIABLES: [&str; 7] = [
    "current",
    "reduction",
    "steps_per_turn",
    "microsteps",
    "reversed",
    "silent",
    "backlash_setting",
];

/// The values of an axis that a reading changed, for `configuration_changed`.
#[derive(Clone, Debug, PartialEq)]
pub struct AxisChange {
    /// `axis1` or `axis2`.
    pub axis: &'static str,
    /// For each variable that changed, `{"before": …, "after": …}` in the form of the state;
    /// `before` is `null` when the configuration was not read.
    pub changes: Map<String, Value>,
}

/// What a reading changed: the points whose status changed, the axes whose configuration did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub points: Vec<Change>,
    pub configuration: Vec<AxisChange>,
}

/// A point whose status changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub point: &'static str,
    pub before: PointStatus,
    pub after: PointStatus,
}

/// What the liaison keeps of the commissioning in this session, and of the configuration.
#[derive(Clone, Debug, Default)]
pub struct Keeper {
    state: Commissioning,
    configuration: Option<Configuration>,
}

fn unread<R>(why: &str) -> Point<R> {
    Point {
        why: Some(why.into()),
        ..Point::default()
    }
}

impl Keeper {
    pub fn new() -> Keeper {
        Keeper::default()
    }

    /// The commissioning as published.
    pub fn state(&self) -> &Commissioning {
        &self.state
    }

    /// The configuration as published: none until read in this session.
    pub fn configuration(&self) -> Option<&Configuration> {
        self.configuration.as_ref()
    }

    /// The session lost: every point unread, `done` unknown (MeS § 3.1); the configuration absent
    /// until it is read again.
    pub fn session_lost(&mut self) {
        self.state = Commissioning::default();
        self.configuration = None;
    }

    /// Applies a reading of `:GVb#`, `:GVB#`, `:GXCS#` (whichever were tried), made at `at_ns` for
    /// `cause`. A reading wholly read becomes the state's `read_at_ns` and `cause`.
    pub fn read(&mut self, reading: Reading, cause: ReadCause, at_ns: u64) -> Changes {
        let configuration = match &reading.configuration {
            Some(Ok(axes)) => self.configure(axes, cause, at_ns),
            _ => Vec::new(),
        };
        Changes {
            points: self.read_points(&reading, cause, at_ns),
            configuration,
        }
    }

    /// The configuration read at `at_ns`; the values that changed, per axis.
    fn configure(
        &mut self,
        [axis1, axis2]: &[AxisConfiguration; 2],
        cause: ReadCause,
        at_ns: u64,
    ) -> Vec<AxisChange> {
        let before = self.configuration.take();
        let after = Configuration {
            axis1: axis1.clone(),
            axis2: axis2.clone(),
            read_at_ns: at_ns,
            cause,
        };
        let pairs = [
            ("axis1", before.as_ref().map(|c| &c.axis1), &after.axis1),
            ("axis2", before.as_ref().map(|c| &c.axis2), &after.axis2),
        ];
        let changes = pairs
            .into_iter()
            .filter_map(|(axis, before, after)| {
                let before = before.map(|b| json!(b));
                let after = json!(after);
                let changes: Map<String, Value> = VARIABLES
                    .iter()
                    .filter_map(|&v| {
                        let b = before.as_ref().map_or(Value::Null, |b| b[v].clone());
                        let a = after[v].clone();
                        (b != a).then(|| (v.to_string(), json!({ "before": b, "after": a })))
                    })
                    .collect();
                (!changes.is_empty()).then_some(AxisChange { axis, changes })
            })
            .collect();
        self.configuration = Some(after);
        changes
    }

    fn read_points(&mut self, reading: &Reading, cause: ReadCause, at_ns: u64) -> Vec<Change> {
        let before = self.state.points.statuses();
        let points = &mut self.state.points;
        if let Some(hardware) = reading.hardware {
            match hardware {
                Ok((driver, board)) => {
                    let tmc_spi = (1..=4).contains(&driver);
                    points.hardware = Point {
                        status: if tmc_spi {
                            PointStatus::Done
                        } else {
                            PointStatus::Impossible
                        },
                        read: Some(HardwareRead {
                            driver,
                            driver_name: driver_name(driver),
                            board,
                        }),
                        read_at_ns: Some(at_ns),
                        why: (!tmc_spi).then(|| why::NOT_TMC_SPI.into()),
                        warning: (board == 240 && driver == 4)
                            .then(|| warning::TMC2160_READS_AS_2660.into()),
                    };
                    // § 2.4: without the patch 0006 in the contract, never applicable.
                    let pps_board = matches!(board, 240 | 260);
                    points.gnss_time = Point {
                        status: PointStatus::NotApplicable,
                        read: Some(GnssTimeRead { board }),
                        read_at_ns: Some(at_ns),
                        why: Some(
                            if pps_board {
                                why::PPS_PATCH_NOT_IN_CONTRACT
                            } else {
                                why::BOARD
                            }
                            .into(),
                        ),
                        warning: None,
                    };
                }
                Err(()) => {
                    points.hardware = unread(why::READ_FAILED);
                    points.gnss_time = unread(why::READ_FAILED);
                }
            }
        }
        if let Some(configuration) = &reading.configuration {
            points.microsteps = match configuration {
                Ok([axis1, axis2]) => Point {
                    status: if axis1.microsteps == MICROSTEPS && axis2.microsteps == MICROSTEPS {
                        PointStatus::Done
                    } else {
                        PointStatus::NotDone
                    },
                    read: Some(MicrostepsRead {
                        axis1: axis1.microsteps,
                        axis2: axis2.microsteps,
                    }),
                    read_at_ns: Some(at_ns),
                    why: None,
                    warning: None,
                },
                Err(()) => unread(why::READ_FAILED),
            };
        }
        let tried = reading.hardware.is_some() || reading.configuration.is_some();
        let failed = matches!(reading.hardware, Some(Err(())))
            || matches!(reading.configuration, Some(Err(())));
        if tried && !failed {
            self.state.read_at_ns = Some(at_ns);
            self.state.cause = Some(cause);
        }
        self.settle(before)
    }

    /// Applies a valid `:GXAS#` of the session, its number `reading`: the tracking compensation
    /// (byte 2 bits 4-5) and the mount type (byte 1 bits 4-6), without a frame more (§ 2.3).
    pub fn gxas(
        &mut self,
        compensation: u8,
        mount_type: u8,
        reading: u64,
        at_ns: u64,
    ) -> Vec<Change> {
        let before = self.state.points.statuses();
        let alt_az = matches!(mount_type, 3 | 4);
        self.state.points.tracking_compensation = Point {
            status: if alt_az {
                PointStatus::NotApplicable
            } else if compensation == BOTH_AXES {
                PointStatus::Done
            } else {
                PointStatus::NotDone
            },
            read: Some(TrackingCompensationRead {
                value: compensation,
                mount_type,
                reading,
            }),
            read_at_ns: Some(at_ns),
            why: alt_az.then(|| why::ALT_AZ.into()),
            warning: None,
        };
        self.settle(before)
    }

    /// `done` and `impossible` drawn again (§ 3.2); the points whose status changed.
    fn settle(&mut self, before: [PointStatus; 4]) -> Vec<Change> {
        let after = self.state.points.statuses();
        self.state.done = Done::of(&after);
        self.state.impossible = self.state.points.hardware.status == PointStatus::Impossible;
        [
            "hardware",
            "microsteps",
            "tracking_compensation",
            "gnss_time",
        ]
        .into_iter()
        .zip(before.into_iter().zip(after))
        .filter(|(_, (b, a))| b != a)
        .map(|(point, (before, after))| Change {
            point,
            before,
            after,
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PointStatus as P;
    use cyclops_messages::liaison::{BacklashSetting, Current};

    /// A motor of the blank fake mount (`EEPROM.cpp:677-695`), at the exponent `microsteps`.
    fn motor(microsteps: u8) -> AxisConfiguration {
        AxisConfiguration {
            current: Current {
                low_ma: 1000,
                high_ma: 1500,
            },
            reduction: 1_800_000,
            steps_per_turn: 200,
            microsteps,
            reversed: false,
            silent: false,
            backlash_setting: BacklashSetting {
                arcsec: 0,
                rate: 16,
            },
        }
    }

    fn axes(axis1: u8, axis2: u8) -> [AxisConfiguration; 2] {
        [motor(axis1), motor(axis2)]
    }

    fn full(hardware: (i32, i32), microsteps: (u8, u8)) -> Reading {
        Reading {
            hardware: Some(Ok(hardware)),
            configuration: Some(Ok(axes(microsteps.0, microsteps.1))),
        }
    }

    /// `:GXCS#` alone, as the periodic re-reading reads it.
    fn configuration(axes: [AxisConfiguration; 2]) -> Reading {
        Reading {
            hardware: None,
            configuration: Some(Ok(axes)),
        }
    }

    /// The fake mount (a 240 compiled for the TMC5160), blank, alt-az: the microsteps at 1/16 are
    /// the one point not done; at 1/256, everything that applies is done.
    #[test]
    fn the_blank_fake_mount_reads_not_done_then_done_at_1_256() {
        let mut k = Keeper::new();
        assert_eq!(k.state().done, Done::Unknown);
        let changes = k
            .read(full((3, 240), (4, 4)), ReadCause::Opening, 10)
            .points;
        assert_eq!(changes.len(), 3, "{changes:?}");
        assert_eq!(k.state().done, Done::No, "what is read says false");
        assert_eq!(k.state().points.gnss_time.status, P::NotApplicable);
        assert_eq!(
            k.state().points.gnss_time.why.as_deref(),
            Some(why::PPS_PATCH_NOT_IN_CONTRACT)
        );
        assert_eq!(
            (k.state().read_at_ns, k.state().cause),
            (Some(10), Some(ReadCause::Opening))
        );
        k.gxas(2, 3, 1, 11);
        assert_eq!(
            k.state().points.tracking_compensation.status,
            P::NotApplicable
        );
        let changes = k
            .read(configuration(axes(8, 8)), ReadCause::Period, 20)
            .points;
        assert_eq!(
            changes,
            [Change {
                point: "microsteps",
                before: P::NotDone,
                after: P::Done
            }]
        );
        assert_eq!(k.state().done, Done::Yes);
        assert_eq!(k.state().cause, Some(ReadCause::Period));
        assert_eq!(
            k.state().points.hardware.read_at_ns,
            Some(10),
            "not read again"
        );
    }

    /// § 3.2: `"unknown"` while a point is unread — the mount type before the first `:GXAS#`
    /// included — unless what is read already says false; `true` once all are done or not
    /// applicable.
    #[test]
    fn done_is_unknown_until_every_point_is_read_unless_one_says_false() {
        let mut k = Keeper::new();
        k.read(full((3, 240), (8, 8)), ReadCause::Opening, 1);
        assert_eq!(k.state().done, Done::Unknown, "the mount type not read yet");
        k.gxas(1, 1, 1, 2);
        assert_eq!(k.state().done, Done::No, "a German mount in RA only");
        k.gxas(2, 1, 2, 3);
        assert_eq!(k.state().done, Done::Yes);
        k.session_lost();
        assert_eq!(k.state().done, Done::Unknown);
        assert_eq!(k.state().points.statuses(), [P::Unread; 4]);
        assert_eq!(k.state().read_at_ns, None);
    }

    /// § 2.1: −1, 0, or a value out of the enumeration fall; 4 on a 240 is done, and said.
    #[test]
    fn the_hardware_floor_falls_off_the_tmc_drivers_and_a_2160_is_said() {
        for driver in [-1, 0, 5, 9] {
            let mut k = Keeper::new();
            k.read(full((driver, 240), (8, 8)), ReadCause::Opening, 1);
            k.gxas(2, 1, 1, 2);
            let s = k.state();
            assert_eq!(s.points.hardware.status, P::Impossible, "{driver}");
            assert_eq!(s.points.hardware.why.as_deref(), Some(why::NOT_TMC_SPI));
            assert!(s.impossible);
            assert_eq!(s.done, Done::No);
        }
        for (driver, board, warned) in [(4, 240, true), (4, 260, false), (1, 240, false)] {
            let mut k = Keeper::new();
            k.read(full((driver, board), (8, 8)), ReadCause::Opening, 1);
            let hw = &k.state().points.hardware;
            assert_eq!(hw.status, P::Done);
            assert_eq!(
                hw.warning.as_deref() == Some(warning::TMC2160_READS_AS_2660),
                warned,
                "{driver} on {board}"
            );
            assert!(!k.state().impossible);
        }
        let mut k = Keeper::new();
        k.read(full((3, 250), (8, 8)), ReadCause::Opening, 1);
        assert_eq!(k.state().points.gnss_time.why.as_deref(), Some(why::BOARD));
    }

    /// § 3.1: a failed reading leaves its points unread, and is not the state's last reading.
    #[test]
    fn a_failed_reading_leaves_its_points_unread() {
        let mut k = Keeper::new();
        k.read(full((3, 240), (8, 8)), ReadCause::Opening, 1);
        k.gxas(2, 3, 1, 2);
        assert_eq!(k.state().done, Done::Yes);
        let changes = k.read(
            Reading {
                hardware: None,
                configuration: Some(Err(())),
            },
            ReadCause::Period,
            5,
        );
        assert_eq!(changes.points.len(), 1);
        assert_eq!(k.state().points.microsteps.status, P::Unread);
        assert_eq!(
            k.state().points.microsteps.why.as_deref(),
            Some(why::READ_FAILED)
        );
        assert_eq!(k.state().done, Done::Unknown);
        assert_eq!(
            (k.state().read_at_ns, k.state().cause),
            (Some(1), Some(ReadCause::Opening))
        );
        // One axis at 1/256 only is not done.
        k.read(configuration(axes(8, 4)), ReadCause::Request, 6);
        assert_eq!(k.state().points.microsteps.status, P::NotDone);
    }

    /// One `:GXCS#`, two publications: the microsteps' point and the configuration take the same
    /// exponents at the same date (S1; MeS § 2.2).
    #[test]
    fn the_microsteps_and_the_configuration_come_from_one_reading() {
        let mut k = Keeper::new();
        assert_eq!(k.configuration(), None, "absent until read, not zero");
        k.read(full((3, 240), (8, 4)), ReadCause::Opening, 42);
        let c = k.configuration().expect("read");
        let m = &k.state().points.microsteps;
        let r = m.read.as_ref().unwrap();
        assert_eq!((r.axis1, r.axis2), (c.axis1.microsteps, c.axis2.microsteps));
        assert_eq!((m.read_at_ns, c.read_at_ns), (Some(42), 42));
        assert_eq!(c.cause, ReadCause::Opening);
    }

    /// S2: the first reading changes every value of both axes, from nothing; a reading that
    /// changes nothing says nothing; one that changes a value of axis 2 says it alone, before and
    /// after, in the form of the state.
    #[test]
    fn a_reading_says_each_value_it_changed_per_axis_and_nothing_else() {
        let mut k = Keeper::new();
        let first = k
            .read(configuration(axes(4, 4)), ReadCause::Opening, 1)
            .configuration;
        assert_eq!(
            first.iter().map(|a| a.axis).collect::<Vec<_>>(),
            ["axis1", "axis2"]
        );
        for a in &first {
            assert_eq!(a.changes.keys().collect::<Vec<_>>().len(), VARIABLES.len());
            assert_eq!(a.changes["current"]["before"], Value::Null);
            assert_eq!(
                a.changes["current"]["after"],
                json!({"low_ma": 1000, "high_ma": 1500})
            );
        }
        let same = k.read(configuration(axes(4, 4)), ReadCause::Period, 2);
        assert_eq!(same.configuration, []);
        assert_eq!(k.configuration().unwrap().read_at_ns, 2, "read again");
        let mut changed = axes(4, 4);
        changed[1].reversed = true;
        changed[1].backlash_setting.arcsec = 300;
        let next = k
            .read(configuration(changed), ReadCause::Relay, 3)
            .configuration;
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].axis, "axis2");
        assert_eq!(
            Value::Object(next[0].changes.clone()),
            json!({
                "reversed": {"before": false, "after": true},
                "backlash_setting": {
                    "before": {"arcsec": 0, "rate": 16},
                    "after": {"arcsec": 300, "rate": 16},
                },
            })
        );
        assert_eq!(k.configuration().unwrap().cause, ReadCause::Relay);
    }

    /// A failed reading of `:GXCS#` publishes nothing of it: the configuration keeps the last one
    /// read well, its date and its cause, and says no change; before any reading done well it stays
    /// absent. The loss of the session makes it absent.
    #[test]
    fn a_failed_reading_keeps_the_configuration_read_well() {
        let failed = Reading {
            hardware: None,
            configuration: Some(Err(())),
        };
        let mut k = Keeper::new();
        assert_eq!(
            k.read(failed.clone(), ReadCause::Opening, 1).configuration,
            []
        );
        assert_eq!(k.configuration(), None);
        k.read(configuration(axes(8, 8)), ReadCause::Opening, 2);
        let read = k.configuration().cloned();
        let changes = k.read(failed, ReadCause::Period, 3);
        assert_eq!(changes.configuration, []);
        assert_eq!(k.configuration().cloned(), read);
        assert_eq!(k.configuration().unwrap().read_at_ns, 2);
        assert_eq!(k.state().points.microsteps.status, P::Unread);
        k.session_lost();
        assert_eq!(k.configuration(), None);
    }
}
