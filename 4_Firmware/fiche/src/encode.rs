//! From a [`Fiche`] to its bytes (§ 10.3): the keys in the order of the contract's tables, the
//! lists sorted, the numbers in their shortest form, UTF-8 without a BOM — then read back and
//! checked (§ 11, step 1).

use crate::json::{self, Json};
use crate::model::*;
use crate::{FORMAT, FORMAT_VERSION, Refusal, Rule};

pub(crate) fn encode(fiche: &Fiche) -> Result<Vec<u8>, Refusal> {
    let mut sorted = fiche.clone();
    sorted.terms.sort_by(|a, b| a.id.cmp(&b.id));
    sorted.prescriptions.sort_by(|a, b| a.id.cmp(&b.id));
    sorted.settings.sort_by(|a, b| a.id.cmp(&b.id));
    sorted
        .lineage
        .recordings
        .sort_by(|a, b| a.name.cmp(&b.name));

    let doc = Enc::default().fiche(&sorted)?;
    let mut text = String::new();
    json::write(&doc, &mut text);
    let bytes = text.into_bytes();

    // Read back, as a reader of this version would: the writer never publishes what a reader
    // refuses, and what it reads back is what it was given.
    let reading = crate::decode(&bytes)?;
    if reading.fiche != sorted {
        return Err(Refusal::invalid(
            Rule::Form("§ 11"),
            "",
            "the bytes do not read back as the fiche written",
        ));
    }
    Ok(bytes)
}

/// An object under construction, its keys in the order given.
struct O(Vec<(String, Json)>);

impl O {
    fn new() -> Self {
        O(Vec::new())
    }
    fn put(mut self, key: &str, value: Json) -> Self {
        self.0.push((key.to_owned(), value));
        self
    }
    fn opt(self, key: &str, value: Option<Json>) -> Self {
        match value {
            Some(v) => self.put(key, v),
            None => self,
        }
    }
    fn state(state: &str) -> Self {
        O::new().put("state", s(state))
    }
    fn kind(kind: &str) -> Self {
        O::new().put("kind", s(kind))
    }
    fn done(self) -> Json {
        Json::Object(self.0)
    }
}

fn s(text: &str) -> Json {
    Json::String(text.to_owned())
}

fn int(n: u64) -> Json {
    Json::Number(n.to_string())
}

fn strs(list: &[String]) -> Json {
    Json::Array(list.iter().map(|x| s(x)).collect())
}

/// The encoder: it remembers the first number that is not finite, which no JSON can hold.
#[derive(Default)]
struct Enc {
    path: Vec<String>,
}

type E = Result<Json, Refusal>;

impl Enc {
    fn at(&self) -> String {
        self.path.join(".")
    }

    fn real(&self, x: f64, key: &str) -> E {
        json::real_text(x).map(Json::Number).ok_or_else(|| {
            let at = if self.path.is_empty() {
                key.to_owned()
            } else {
                format!("{}.{key}", self.at())
            };
            Refusal::invalid(
                Rule::FiniteNumbers,
                &at,
                format!("{x} is not a finite number"),
            )
        })
    }

    fn reals(&self, xs: &[f64], key: &str) -> E {
        Ok(Json::Array(
            xs.iter()
                .map(|x| self.real(*x, key))
                .collect::<Result<_, _>>()?,
        ))
    }

    fn unread(&self, what: &str) -> Refusal {
        Refusal::invalid(
            Rule::Lists,
            &self.at(),
            format!("{what} of a format this crate does not read cannot be written"),
        )
    }

    fn mesure(&self, m: &Mesure, key: &str) -> E {
        Ok(O::new()
            .put("est", self.real(m.est, key)?)
            .put("sigma", self.real(m.sigma, key)?)
            .done())
    }

    fn sha(x: &Sha256) -> Json {
        s(x.as_str())
    }

    fn fiche(&mut self, f: &Fiche) -> E {
        let terms = f
            .terms
            .iter()
            .map(|t| {
                self.path = vec![format!("terms[{}]", t.id)];
                self.term(t)
            })
            .collect::<Result<_, _>>()?;
        let prescriptions = f
            .prescriptions
            .iter()
            .map(|p| {
                self.path = vec![format!("prescriptions[{}]", p.id)];
                self.prescription(p)
            })
            .collect::<Result<_, _>>()?;
        let settings = f
            .settings
            .iter()
            .map(|x| {
                self.path = vec![format!("settings[{}]", x.id)];
                self.setting(x)
            })
            .collect::<Result<_, _>>()?;
        self.path = vec!["lineage".into()];
        let lineage = self.lineage(&f.lineage)?;
        self.path = vec!["axes".into()];
        let axes = O::new()
            .put("axis1", self.axis(&f.axes.axis1)?)
            .put("axis2", self.axis(&f.axes.axis2)?)
            .done();
        Ok(O::new()
            .put("format", s(FORMAT))
            .put("format_version", s(FORMAT_VERSION))
            .put(
                "mount",
                O::new()
                    .put("id", s(f.mount.id.as_str()))
                    .put("family", s(f.mount.family.name()))
                    .opt("variant", f.mount.variant.as_ref().map(|v| s(v.name())))
                    .done(),
            )
            .put("lineage", lineage)
            .put("axes", axes)
            .put("terms", Json::Array(terms))
            .put("prescriptions", Json::Array(prescriptions))
            .put("settings", Json::Array(settings))
            .done())
    }

    // ------------------------------------------------------------------------------------ § 3

    fn lineage(&self, l: &Lineage) -> E {
        let parent = match &l.parent {
            Parent::None => O::state("none"),
            Parent::Version { sha256 } => O::state("version").put("sha256", Self::sha(sha256)),
        };
        let recordings = l
            .recordings
            .iter()
            .map(|r| {
                O::new()
                    .put("id", s(&r.id))
                    .put("name", s(&r.name))
                    .put("bytes", int(r.bytes))
                    .put("sha256", Self::sha(&r.sha256))
                    .put(
                        "utc",
                        match &r.utc {
                            Utc::Established { first, last } => O::state("established")
                                .put("first", s(first))
                                .put("last", s(last)),
                            Utc::NotEstablished => O::state("not_established"),
                        }
                        .done(),
                    )
                    .done()
            })
            .collect();
        let declaration = match &l.declaration {
            Declaration::Declared { sha256 } => {
                O::state("declared").put("sha256", Self::sha(sha256))
            }
            Declaration::None => O::state("none"),
        };
        let holding = match l.budget.holding {
            Holding::Given {
                rms_rad,
                exposure_s,
            } => O::state("given")
                .put("rms_rad", self.real(rms_rad, "budget.holding.rms_rad")?)
                .put(
                    "exposure_s",
                    self.real(exposure_s, "budget.holding.exposure_s")?,
                ),
            Holding::None => O::state("none"),
        };
        let pointing = match l.budget.pointing {
            Pointing::Given { peak_rad } => {
                O::state("given").put("peak_rad", self.real(peak_rad, "budget.pointing.peak_rad")?)
            }
            Pointing::None => O::state("none"),
        };
        let imaging = match l.imaging {
            Imaging::Given { scale_rad_per_px } => O::state("given").put(
                "scale_rad_per_px",
                self.real(scale_rad_per_px, "imaging.scale_rad_per_px")?,
            ),
            Imaging::None => O::state("none"),
        };
        Ok(O::new()
            .put("parent", parent.done())
            .put(
                "algorithm",
                O::new()
                    .put("software", s(&l.algorithm.software))
                    .put("version", s(&l.algorithm.version))
                    .done(),
            )
            .put("recordings", Json::Array(recordings))
            .put("declaration", declaration.done())
            .put(
                "budget",
                O::new()
                    .put("holding", holding.done())
                    .put("pointing", pointing.done())
                    .done(),
            )
            .put("imaging", imaging.done())
            .done())
    }

    // ------------------------------------------------------------------------------------ § 4

    fn axis(&self, a: &AxisModel) -> E {
        let stages = match &a.chain.stages {
            Some(stages) => Some(Json::Array(
                stages
                    .iter()
                    .map(|st| {
                        let ratio = match &st.ratio {
                            StageRatio::Declared { value } => {
                                O::state("declared").put("value", self.real(*value, "value")?)
                            }
                            StageRatio::Identified { measure } => O::state("identified")
                                .put("measure", self.mesure(measure, "measure")?),
                        };
                        Ok(O::new()
                            .put("id", s(&st.id))
                            .put("type", s(st.stage_type.name()))
                            .put("ratio", ratio.done())
                            .opt(
                                "teeth",
                                st.teeth.as_ref().map(|t| {
                                    O::new()
                                        .put("input", int(t.input))
                                        .put("output", int(t.output))
                                        .done()
                                }),
                            )
                            .done())
                    })
                    .collect::<Result<_, Refusal>>()?,
            )),
            None => None,
        };
        Ok(O::new()
            .put("role", s(a.role.name()))
            .put(
                "chain",
                O::new()
                    .put("origin", s(a.chain.origin.name()))
                    .opt("stages", stages)
                    .done(),
            )
            .done())
    }

    // ------------------------------------------------------------------------------------ § 5

    fn term(&self, t: &Term) -> E {
        let attachment = t.attachment.as_ref().map(|a| match a {
            Attachment::Attached { stage, line } => {
                let o = O::state("attached").put("stage", s(stage));
                match line {
                    Some(l) => Ok(o
                        .put("part", s(l.part.name()))
                        .put("harmonic", int(l.harmonic))
                        .put("expected_k", self.real(l.expected_k, "expected_k")?)
                        .done()),
                    None => Ok(o.done()),
                }
            }
            Attachment::Unattached => Ok(O::state("unattached").done()),
        });
        let value = t.value.as_ref().map(|v| self.value(v));
        let effect = t.effect.as_ref().map(|e| self.effect(e, O::new()));
        let remaining = t.remaining.as_ref().map(|r| match r {
            Remaining::Measured(e) => self.effect(e, O::state("measured")),
            Remaining::NotMeasured => Ok(O::state("not_measured").done()),
        });
        let provenance = t.provenance.as_ref().map(|p| self.provenance(p));
        let validity = t.validity.as_ref().map(|v| self.validity(v));
        Ok(O::new()
            .put("id", s(&t.id))
            .put("axis", s(t.axis.name()))
            .put("kind", s(t.kind.name()))
            .put("domain", s(t.domain.name()))
            .opt("attachment", attachment.transpose()?)
            .put("status", Self::status(&t.status))
            .opt("value", value.transpose()?)
            .opt("effect", effect.transpose()?)
            .opt("remaining", remaining.transpose()?)
            .opt("provenance", provenance.transpose()?)
            .opt("validity", validity.transpose()?)
            .done())
    }

    fn status(status: &Status) -> Json {
        let needs = |needs: &[Need]| {
            Json::Array(
                needs
                    .iter()
                    .map(|n| {
                        match n {
                            Need::Sensor { sensor } => {
                                O::kind("sensor").put("sensor", s(sensor.name()))
                            }
                            Need::Protocol { protocol } => {
                                O::kind("protocol").put("protocol", s(protocol))
                            }
                            Need::Coverage { pier_side } => {
                                O::kind("coverage").put("pier_side", s(pier_side.name()))
                            }
                            Need::Sky => O::kind("sky"),
                            Need::Unknown { kind } => O::kind(kind),
                        }
                        .done()
                    })
                    .collect(),
            )
        };
        let o = O::state(status.name());
        match status {
            Status::Compensated(By::Cyclops) => o.put("by", s("cyclops")),
            Status::Compensated(By::Board { setting }) => {
                o.put("by", s("board")).put("setting", s(setting))
            }
            Status::Compensated(By::Prescription { prescription }) => o
                .put("by", s("prescription"))
                .put("prescription", s(prescription)),
            Status::Prescribed { prescription } => o.put("prescription", s(prescription)),
            Status::Reported { why } => o.put("why", s(why.name())),
            Status::NotIdentifiable {
                confounded_with,
                needs: n,
            } => o
                .put(
                    "confounded_with",
                    Json::Array(
                        confounded_with
                            .iter()
                            .map(|c| {
                                match c {
                                    Confound::Term { term } => O::kind("term").put("term", s(term)),
                                    Confound::Effect { effect } => {
                                        O::kind("effect").put("effect", s(effect.name()))
                                    }
                                }
                                .done()
                            })
                            .collect(),
                    ),
                )
                .put("needs", needs(n)),
            Status::NotMeasured { needs: n } => o.put("needs", needs(n)),
        }
        .done()
    }

    fn phase_origin(origin: &PhaseOrigin) -> Json {
        match origin {
            PhaseOrigin::Session { recording } => {
                O::state("session").put("recording", s(recording))
            }
            PhaseOrigin::Electrical => O::state("electrical"),
        }
        .done()
    }

    fn value(&self, v: &TermValue) -> E {
        Ok(match v {
            TermValue::Ratio(r) => O::new().put(
                "motor_turns_per_axis_turn",
                self.mesure(&r.motor_turns_per_axis_turn, "motor_turns_per_axis_turn")?,
            ),
            TermValue::Line(l) => O::new()
                .put("k", self.mesure(&l.k, "k")?)
                .put(
                    "amplitude_rad",
                    self.mesure(&l.amplitude_rad, "amplitude_rad")?,
                )
                .put("phase_rad", self.mesure(&l.phase_rad, "phase_rad")?)
                .put("phase_origin", Self::phase_origin(&l.phase_origin))
                .opt(
                    "nonrepeatable_rad",
                    l.nonrepeatable_rad
                        .as_ref()
                        .map(|m| self.mesure(m, "nonrepeatable_rad"))
                        .transpose()?,
                ),
            TermValue::FullStepError(fs) => O::new().put(
                "points",
                Json::Array(
                    fs.points
                        .iter()
                        .map(|p| {
                            let harmonics = p
                                .harmonics
                                .iter()
                                .map(|h| {
                                    Ok(O::new()
                                        .put("k", self.mesure(&h.k, "k")?)
                                        .put(
                                            "amplitude_rad",
                                            self.mesure(&h.amplitude_rad, "amplitude_rad")?,
                                        )
                                        .put("phase_rad", self.mesure(&h.phase_rad, "phase_rad")?)
                                        .put("phase_origin", Self::phase_origin(&h.phase_origin))
                                        .done())
                                })
                                .collect::<Result<_, Refusal>>()?;
                            Ok(O::new()
                                .put("current", config_value(&ConfigValue::Current(p.current)))
                                .put("harmonics", Json::Array(harmonics))
                                .done())
                        })
                        .collect::<Result<_, Refusal>>()?,
                ),
            ),
            TermValue::Stiffness(st) => {
                let spring = |sp: &Spring| -> E {
                    Ok(O::new()
                        .put(
                            "soft_n_m_per_rad",
                            self.mesure(&sp.soft_n_m_per_rad, "soft_n_m_per_rad")?,
                        )
                        .put(
                            "hard_n_m_per_rad",
                            self.mesure(&sp.hard_n_m_per_rad, "hard_n_m_per_rad")?,
                        )
                        .put(
                            "hard_threshold_n_m",
                            self.mesure(&sp.hard_threshold_n_m, "hard_threshold_n_m")?,
                        )
                        .done())
                };
                O::new()
                    .put("positive", spring(&st.positive)?)
                    .put("negative", spring(&st.negative)?)
            }
            TermValue::Backlash(b) => O::new()
                .put(
                    "lost_motion_rad",
                    self.mesure(&b.lost_motion_rad, "lost_motion_rad")?,
                )
                .put(
                    "hysteresis_rad",
                    self.mesure(&b.hysteresis_rad, "hysteresis_rad")?,
                )
                .put("signature", s(b.signature.name())),
            TermValue::Resonance(r) => O::new()
                .put(
                    "frequency_hz",
                    self.mesure(&r.frequency_hz, "frequency_hz")?,
                )
                .put(
                    "damping_ratio",
                    self.mesure(&r.damping_ratio, "damping_ratio")?,
                ),
            TermValue::GeometricResidual(g) => O::new()
                .put("pier_side", s(g.pier_side.name()))
                .put(
                    "axis1_nodes_rad",
                    self.reals(&g.axis1_nodes_rad, "axis1_nodes_rad")?,
                )
                .put(
                    "axis2_nodes_rad",
                    self.reals(&g.axis2_nodes_rad, "axis2_nodes_rad")?,
                )
                .put(
                    "residual_rad",
                    Json::Array(
                        g.residual_rad
                            .iter()
                            .map(|row| {
                                Ok(Json::Array(
                                    row.iter()
                                        .map(|m| self.mesure(m, "residual_rad"))
                                        .collect::<Result<_, Refusal>>()?,
                                ))
                            })
                            .collect::<Result<_, Refusal>>()?,
                    ),
                ),
            TermValue::Unread => return Err(self.unread("the value of a term")),
        }
        .done())
    }

    /// An effect (§ 5.3), after the fields `head` already holds (`state`, for a remaining).
    fn effect(&self, e: &Effect, head: O) -> E {
        let pixels = match e.pixels {
            Pixels::Computed { peak } => O::state("computed").put("peak", self.real(peak, "peak")?),
            Pixels::NoScale => O::state("no_scale"),
        };
        let verdict = match &e.verdict {
            Verdict::Judged { budget, result } => O::state("judged")
                .put("budget", s(budget.name()))
                .put("result", s(result.name())),
            Verdict::NoBudget => O::state("no_budget"),
        };
        Ok(head
            .put("sky_peak_rad", self.real(e.sky_peak_rad, "sky_peak_rad")?)
            .put("sky_rms_rad", self.real(e.sky_rms_rad, "sky_rms_rad")?)
            .put("pixels", pixels.done())
            .put("verdict", verdict.done())
            .done())
    }

    fn provenance(&self, p: &Provenance) -> E {
        let sources = p
            .sources
            .iter()
            .map(|src| {
                Ok(match src {
                    Source::Board => O::kind("board"),
                    Source::Sky { floor_rad } => {
                        O::kind("sky").put("floor_rad", self.real(*floor_rad, "floor_rad")?)
                    }
                    Source::AngleSensor { floor_rad } => O::kind("angle_sensor")
                        .put("floor_rad", self.real(*floor_rad, "floor_rad")?),
                    Source::Accelerometer { floor_m_per_s2 } => O::kind("accelerometer").put(
                        "floor_m_per_s2",
                        self.real(*floor_m_per_s2, "floor_m_per_s2")?,
                    ),
                    Source::Gyro { floor_rad_per_s } => O::kind("gyro").put(
                        "floor_rad_per_s",
                        self.real(*floor_rad_per_s, "floor_rad_per_s")?,
                    ),
                    Source::Unknown { kind } => O::kind(kind),
                }
                .done())
            })
            .collect::<Result<_, Refusal>>()?;
        Ok(O::new()
            .put("recordings", strs(&p.recordings))
            .put("protocol", s(&p.protocol))
            .put("sources", Json::Array(sources))
            .done())
    }

    fn validity(&self, v: &Validity) -> E {
        let deps = v
            .depends_on
            .iter()
            .map(|d| {
                let at_measure = match &d.at_measure {
                    AtMeasure::Unknown => O::state("unknown"),
                    AtMeasure::Equals(value) => {
                        O::state("known").put("equals", self.config(value)?)
                    }
                    AtMeasure::OneOf(values) => O::state("known").put(
                        "one_of",
                        Json::Array(
                            values
                                .iter()
                                .map(|v| self.config(v))
                                .collect::<Result<_, Refusal>>()?,
                        ),
                    ),
                    AtMeasure::Range { min, max } => O::state("known").put(
                        "range",
                        Json::Array(vec![self.real(*min, "range")?, self.real(*max, "range")?]),
                    ),
                    AtMeasure::Unread => return Err(self.unread("a value at the measure")),
                };
                Ok(O::new()
                    .put("variable", s(d.variable.name()))
                    .opt("axis", d.axis.map(|a| s(a.name())))
                    .put("at_measure", at_measure.done())
                    .done())
            })
            .collect::<Result<_, Refusal>>()?;
        Ok(O::new().put("depends_on", Json::Array(deps)).done())
    }

    fn config(&self, v: &ConfigValue) -> E {
        match v {
            ConfigValue::Number(x) => self.real(*x, "temperature"),
            other => Ok(config_value(other)),
        }
    }

    fn board(&self, v: &BoardValue) -> E {
        match v {
            BoardValue::Known(v) => self.config(v),
            BoardValue::Unread => Err(self.unread("a board value")),
        }
    }

    // ------------------------------------------------------------------------------------ § 7

    fn history<S>(entries: &[HistoryEntry<S>], name: fn(&S) -> &'static str) -> Json {
        Json::Array(
            entries
                .iter()
                .map(|e| {
                    O::new()
                        .put("state", s(name(&e.state)))
                        .put("at", Self::at_json(&e.at))
                        .done()
                })
                .collect(),
        )
    }

    fn at_json(at: &At) -> Json {
        match at {
            At::ThisVersion => O::kind("this_version"),
            At::Version { sha256 } => O::kind("version").put("sha256", Self::sha(sha256)),
            At::Recording { recording } => O::kind("recording").put("recording", s(recording)),
        }
        .done()
    }

    fn prescription(&self, p: &Prescription) -> E {
        let action = match &p.action {
            Action::ImbalanceMass {
                mass_kg,
                arm_m,
                torque_sign,
            } => O::kind("imbalance_mass")
                .put("mass_kg", self.real(*mass_kg, "mass_kg")?)
                .put("arm_m", self.real(*arm_m, "arm_m")?)
                .put("torque_sign", Json::Number(torque_sign.to_string())),
            Action::BeltTension { tension_n } => {
                O::kind("belt_tension").put("tension_n", self.real(*tension_n, "tension_n")?)
            }
            Action::Unknown { .. } => return Err(self.unread("an action")),
        };
        let torque = match p.cost.torque {
            TorqueCost::Computed { n_m } => O::state("computed").put("n_m", self.real(n_m, "n_m")?),
            TorqueCost::NotComputed => O::state("not_computed"),
        };
        let goto_margin = match p.cost.goto_margin {
            GotoMarginCost::Measured { fraction } => {
                O::state("measured").put("fraction", self.real(fraction, "fraction")?)
            }
            GotoMarginCost::NotMeasured => O::state("not_measured"),
        };
        let wear = match p.cost.wear {
            WearCost::Assessed { level } => O::state("assessed").put("level", s(level.name())),
            WearCost::NotAssessed => O::state("not_assessed"),
        };
        Ok(O::new()
            .put("id", s(&p.id))
            .opt("axis", p.axis.map(|a| s(a.name())))
            .put("action", action.done())
            .put(
                "cost",
                O::new()
                    .put("torque", torque.done())
                    .put("goto_margin", goto_margin.done())
                    .put("wear", wear.done())
                    .done(),
            )
            .put(
                "justification",
                O::new().put("terms", strs(&p.justification.terms)).done(),
            )
            .put(
                "state",
                O::state(p.state.state.name())
                    .put(
                        "history",
                        Self::history(&p.state.history, PrescriptionStep::name),
                    )
                    .done(),
            )
            .done())
    }

    // ------------------------------------------------------------------------------------ § 8

    fn setting(&self, x: &Setting) -> E {
        let evidence = match &x.justification.evidence {
            Evidence::Measured {
                measured_key,
                measured,
                resolution_key,
                resolution,
            } => O::kind("measured")
                .put(measured_key, self.mesure(measured, measured_key)?)
                .put(resolution_key, self.real(*resolution, resolution_key)?),
            Evidence::Compared { candidates } => O::kind("compared").put(
                "candidates",
                Json::Array(
                    candidates
                        .iter()
                        .map(|c| {
                            Ok(O::new()
                                .put("board_value", self.board(&c.board_value)?)
                                .put("sky_rms_rad", self.mesure(&c.sky_rms_rad, "sky_rms_rad")?)
                                .done())
                        })
                        .collect::<Result<_, Refusal>>()?,
                ),
            ),
        };
        let restored = x.state.previous_restored.as_ref().map(|r| {
            match r {
                Restored::ReadBack { at } => O::state("read_back").put("at", Self::at_json(at)),
                Restored::NotReadBack => O::state("not_read_back"),
            }
            .done()
        });
        Ok(O::new()
            .put("id", s(&x.id))
            .opt("axis", x.axis.map(|a| s(a.name())))
            .put("kind", s(x.kind.name()))
            .put("board_value", self.board(&x.board_value)?)
            .put("previous", self.board(&x.previous)?)
            .put("volatile", Json::Bool(x.volatile))
            .put(
                "justification",
                O::new()
                    .put("terms", strs(&x.justification.terms))
                    .put("evidence", evidence.done())
                    .done(),
            )
            .put(
                "state",
                O::state(x.state.state.name())
                    .put(
                        "history",
                        Self::history(&x.state.history, SettingStep::name),
                    )
                    .opt("previous_restored", restored)
                    .done(),
            )
            .done())
    }
}

/// A configuration value that holds no real (a real goes through `Enc::config`).
fn config_value(v: &ConfigValue) -> Json {
    match v {
        ConfigValue::Current(c) => O::new()
            .put("low_ma", int(c.low_ma))
            .put("high_ma", int(c.high_ma))
            .done(),
        ConfigValue::Integer(n) => int(*n),
        ConfigValue::Flag(b) => Json::Bool(*b),
        ConfigValue::Text(t) => s(t),
        ConfigValue::Backlash(b) => O::new()
            .put("arcsec", int(b.arcsec))
            .put("rate", int(b.rate))
            .done(),
        ConfigValue::Driver(d) => O::new()
            .put("axis_driver", int(d.axis_driver))
            .put("board", int(d.board))
            .done(),
        // Unreachable through `Enc::config`; a real is written by its form all the same.
        ConfigValue::Number(x) => json::real_text(*x).map_or(Json::Null, Json::Number),
    }
}
