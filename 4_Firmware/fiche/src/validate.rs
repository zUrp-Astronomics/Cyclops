//! The rules of § 2 over a decoded fiche, and the forms of the tables that bind one object to
//! another (§§ 3 to 8). It checks; it recomputes nothing the characterisation computes (an
//! effect, a verdict, an `expected_k`): those it carries.

use crate::model::*;
use crate::{Refusal, Rule};

type R = Result<(), Refusal>;

fn form(section: &'static str, at: &str, detail: impl Into<String>) -> Refusal {
    Refusal::invalid(Rule::Form(section), at, detail)
}

fn fail(rule: Rule, at: &str, detail: impl Into<String>) -> R {
    Err(Refusal::invalid(rule, at, detail))
}

/// `strict`: the fiche's minor is not later than the reader's — a value of an open list it does
/// not know is then a defect (§ 2, rule 6). `required`: the kinds every axis must carry.
pub(crate) fn validate(f: &Fiche, strict: bool, required: &[Kind]) -> R {
    let v = V { f, strict };
    v.mount()?;
    v.lineage()?;
    v.axes()?;
    v.identifiers()?;
    for (i, t) in f.terms.iter().enumerate() {
        v.term(t, &format!("terms[{i}]"))?;
    }
    v.completeness(required)?;
    for (i, p) in f.prescriptions.iter().enumerate() {
        v.prescription(p, &format!("prescriptions[{i}]"))?;
    }
    for (i, s) in f.settings.iter().enumerate() {
        v.setting(s, &format!("settings[{i}]"))?;
    }
    Ok(())
}

struct V<'a> {
    f: &'a Fiche,
    strict: bool,
}

impl V<'_> {
    /// § 2, rule 6: at the reader's own minor, an open list has only the values it knows.
    fn open(&self, unknown: Option<&str>, at: &str) -> R {
        match unknown {
            Some(name) if self.strict => fail(
                Rule::Lists,
                at,
                format!("{name:?} is not a value of its list in the format 1.0"),
            ),
            _ => Ok(()),
        }
    }

    fn nonempty(&self, s: &str, section: &'static str, at: &str) -> R {
        if s.is_empty() {
            Err(form(section, at, "an empty string"))
        } else {
            Ok(())
        }
    }

    /// § 2, rule 2: a measure has a `sigma` strictly positive (and finite, rule 3, already held).
    fn mesure(&self, m: &Mesure, at: &str) -> R {
        if m.sigma > 0.0 {
            Ok(())
        } else {
            fail(
                Rule::MeasureHasUncertainty,
                &format!("{at}.sigma"),
                format!("sigma {} is not strictly positive", m.sigma),
            )
        }
    }

    fn recording_exists(&self, id: &str, at: &str) -> R {
        if self.f.lineage.recordings.iter().any(|r| r.id == id) {
            Ok(())
        } else {
            fail(
                Rule::ReferencesResolve,
                at,
                format!("no recording {id:?} in lineage.recordings"),
            )
        }
    }

    fn term_exists(&self, id: &str, at: &str) -> R {
        if self.f.terms.iter().any(|t| t.id == id) {
            Ok(())
        } else {
            fail(Rule::ReferencesResolve, at, format!("no term {id:?}"))
        }
    }

    // ------------------------------------------------------------------------------------ § 3

    fn mount(&self) -> R {
        let m = &self.f.mount;
        match (&m.variant, m.family) {
            (Some(_), Family::Eq) => Err(form("§ 3", "mount.variant", "a variant in altaz only")),
            (Some(v), Family::Altaz) => self.open(
                matches!(v, Variant::Unknown(_)).then(|| v.name()),
                "mount.variant",
            ),
            (None, _) => Ok(()),
        }
    }

    fn lineage(&self) -> R {
        let l = &self.f.lineage;
        self.nonempty(&l.algorithm.software, "§ 3", "lineage.algorithm.software")?;
        self.nonempty(&l.algorithm.version, "§ 3", "lineage.algorithm.version")?;
        if l.recordings.is_empty() {
            return Err(form("§ 3", "lineage.recordings", "at least one recording"));
        }
        for (i, r) in l.recordings.iter().enumerate() {
            let at = format!("lineage.recordings[{i}]");
            self.nonempty(&r.name, "§ 3", &format!("{at}.name"))?;
            if r.id != format!("r{}", i + 1) {
                return Err(form(
                    "§ 3",
                    &format!("{at}.id"),
                    format!("{:?}: the ids are r1, r2… in the order of the names", r.id),
                ));
            }
            if i > 0 && l.recordings[i - 1].name >= r.name {
                return Err(form(
                    "§ 10.3",
                    &format!("{at}.name"),
                    "the recordings are sorted by name, each once",
                ));
            }
            if let Utc::Established { first, last } = &r.utc {
                for (t, k) in [(first, "first"), (last, "last")] {
                    if !iso_utc(t) {
                        return Err(form(
                            "§ 3",
                            &format!("{at}.utc.{k}"),
                            format!("{t:?} is not an ISO 8601 UTC time"),
                        ));
                    }
                }
                if first > last {
                    return Err(form("§ 3", &format!("{at}.utc"), "first after last"));
                }
            }
        }
        let positive = |x: f64, at: &str| {
            if x > 0.0 {
                Ok(())
            } else {
                Err(form("§ 3", at, format!("{x} is not strictly positive")))
            }
        };
        if let Holding::Given {
            rms_rad,
            exposure_s,
        } = l.budget.holding
        {
            positive(rms_rad, "lineage.budget.holding.rms_rad")?;
            positive(exposure_s, "lineage.budget.holding.exposure_s")?;
        }
        if let Pointing::Given { peak_rad } = l.budget.pointing {
            positive(peak_rad, "lineage.budget.pointing.peak_rad")?;
        }
        if let Imaging::Given { scale_rad_per_px } = l.imaging {
            positive(scale_rad_per_px, "lineage.imaging.scale_rad_per_px")?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------ § 4

    fn axes(&self) -> R {
        for axis in [Axis::Axis1, Axis::Axis2] {
            let a = self.f.axes.get(axis);
            let at = format!("axes.{}", axis.name());
            let roles: &[Role] = match self.f.mount.family {
                Family::Eq => &[Role::Ra, Role::Dec],
                Family::Altaz => &[Role::Az, Role::Alt],
            };
            if !roles.contains(&a.role) {
                return Err(form(
                    "§ 4",
                    &format!("{at}.role"),
                    format!(
                        "{} is not a role of the family {}",
                        a.role.name(),
                        self.f.mount.family.name()
                    ),
                ));
            }
            match (&a.chain.stages, a.chain.origin) {
                (None, Origin::Unknown) => {}
                (Some(_), Origin::Unknown) => {
                    return Err(form(
                        "§ 4",
                        &format!("{at}.chain.stages"),
                        "an unknown chain has no stages",
                    ));
                }
                (None, _) => {
                    return Err(Refusal::invalid(
                        Rule::NoDefault,
                        &format!("{at}.chain.stages"),
                        "a known chain has its stages",
                    ));
                }
                (Some(stages), _) => {
                    if stages.is_empty() {
                        return Err(form(
                            "§ 4",
                            &format!("{at}.chain.stages"),
                            "no empty chain: a direct drive is a stage `direct`",
                        ));
                    }
                    for (i, s) in stages.iter().enumerate() {
                        let sat = format!("{at}.chain.stages[{i}]");
                        if s.id != format!("s{}", i + 1) {
                            return Err(form(
                                "§ 4",
                                &format!("{sat}.id"),
                                format!("{:?}: the stages are s1, s2… in order", s.id),
                            ));
                        }
                        self.open(
                            matches!(s.stage_type, StageType::Unknown(_))
                                .then(|| s.stage_type.name()),
                            &format!("{sat}.type"),
                        )?;
                        match &s.ratio {
                            StageRatio::Declared { value } if *value <= 0.0 => {
                                return Err(form(
                                    "§ 4",
                                    &format!("{sat}.ratio.value"),
                                    "a ratio is strictly positive",
                                ));
                            }
                            StageRatio::Declared { .. } => {}
                            StageRatio::Identified { measure } => {
                                self.mesure(measure, &format!("{sat}.ratio.measure"))?;
                            }
                        }
                        if let Some(t) = &s.teeth
                            && (t.input == 0 || t.output == 0)
                        {
                            return Err(form("§ 4", &format!("{sat}.teeth"), "no zero teeth"));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------ § 5

    /// § 2, rule 4: a term's id begins with its axis; every id is unique. And the lists are sorted
    /// by id (§ 10.3).
    fn identifiers(&self) -> R {
        let f = self.f;
        for (i, t) in f.terms.iter().enumerate() {
            let at = format!("terms[{i}].id");
            let prefix = format!("{}.", t.axis.name());
            if !t.id.starts_with(&prefix) || t.id.len() == prefix.len() {
                return fail(
                    Rule::Identifiers,
                    &at,
                    format!("{:?} does not begin with its axis, {prefix:?}", t.id),
                );
            }
        }
        unique("terms", f.terms.iter().map(|t| t.id.as_str()))?;
        unique(
            "prescriptions",
            f.prescriptions.iter().map(|p| p.id.as_str()),
        )?;
        unique("settings", f.settings.iter().map(|s| s.id.as_str()))?;
        for (i, p) in f.prescriptions.iter().enumerate() {
            self.nonempty(&p.id, "§ 7", &format!("prescriptions[{i}].id"))?;
        }
        for (i, s) in f.settings.iter().enumerate() {
            self.nonempty(&s.id, "§ 8", &format!("settings[{i}].id"))?;
        }
        sorted("terms", f.terms.iter().map(|t| t.id.as_str()))?;
        sorted(
            "prescriptions",
            f.prescriptions.iter().map(|p| p.id.as_str()),
        )?;
        sorted("settings", f.settings.iter().map(|s| s.id.as_str()))
    }

    fn term(&self, t: &Term, at: &str) -> R {
        let unknown_kind = matches!(t.kind, Kind::Unknown(_));
        self.open(unknown_kind.then(|| t.kind.name()), &format!("{at}.kind"))?;

        // The domain its kind fixes (§ 6).
        if let Some(d) = t.kind.domain()
            && d != t.domain
        {
            return Err(form(
                "§ 6",
                &format!("{at}.domain"),
                format!(
                    "a {} is {}, not {}",
                    t.kind.name(),
                    d.name(),
                    t.domain.name()
                ),
            ));
        }

        self.attachment(t, at)?;
        self.status(t, at)?;
        self.presence(t, at)?;
        if let Some(v) = &t.value {
            self.value(t, v, &format!("{at}.value"))?;
        }
        if let Some(e) = &t.effect {
            self.effect(t, e, &format!("{at}.effect"), true)?;
        }
        if let Some(Remaining::Measured(e)) = &t.remaining {
            self.effect(t, e, &format!("{at}.remaining"), false)?;
        }
        if let Some(p) = &t.provenance {
            self.provenance(p, &format!("{at}.provenance"))?;
        }
        if let Some(v) = &t.validity {
            self.validity(t, v, &format!("{at}.validity"))?;
        }
        Ok(())
    }

    /// Whether a kind is attached to a stage (§ 6): a line, the full-step error, the stiffness,
    /// the backlash are; the ratio, the resonance and the geometric residual are the axis's.
    fn attachment(&self, t: &Term, at: &str) -> R {
        let aat = format!("{at}.attachment");
        let attached = match t.kind {
            Kind::Line | Kind::FullStepError | Kind::Stiffness | Kind::Backlash => Some(true),
            Kind::Ratio | Kind::Resonance | Kind::GeometricResidual => Some(false),
            Kind::Unknown(_) => None,
        };
        match (&t.attachment, attached) {
            (None, Some(true)) => {
                return fail(
                    Rule::NoDefault,
                    &aat,
                    format!("a {} is attached", t.kind.name()),
                );
            }
            (Some(_), Some(false)) => {
                return Err(form(
                    "§ 6",
                    &aat,
                    format!("a {} is the axis's, not a stage's", t.kind.name()),
                ));
            }
            _ => {}
        }
        if let Some(Attachment::Attached { stage, line }) = &t.attachment {
            let stages = self
                .f
                .axes
                .get(t.axis)
                .chain
                .stages
                .as_deref()
                .unwrap_or(&[]);
            if stage != "motor" && !stages.iter().any(|s| s.id == *stage) {
                return fail(
                    Rule::ReferencesResolve,
                    &format!("{aat}.stage"),
                    format!("no stage {stage:?} on {}", t.axis.name()),
                );
            }
            // A line's own fields are there if and only if the term is a line: the decoder reads
            // them for a line, requires them, and refuses them on any other kind (§ 10.4).
            if let Some(l) = line {
                self.open(
                    matches!(l.part, Part::Unknown(_)).then(|| l.part.name()),
                    &format!("{aat}.part"),
                )?;
                if l.harmonic == 0 {
                    return Err(form(
                        "§ 6.2",
                        &format!("{aat}.harmonic"),
                        "a harmonic is ≥ 1",
                    ));
                }
            }
        }
        Ok(())
    }

    /// The status and what it cites (§ 5.2; § 2, rule 5).
    fn status(&self, t: &Term, at: &str) -> R {
        let sat = format!("{at}.status");
        let prescription = |id: &str, want: PrescriptionStep, field: &str| -> R {
            let fat = format!("{sat}.{field}");
            match self.f.prescriptions.iter().find(|p| p.id == id) {
                None => fail(
                    Rule::ReferencesResolve,
                    &fat,
                    format!("no prescription {id:?}"),
                ),
                Some(p) if p.state.state != want => Err(form(
                    "§ 5.2",
                    &fat,
                    format!(
                        "a {} term cites a prescription {}, not {}",
                        t.status.name(),
                        want.name(),
                        p.state.state.name()
                    ),
                )),
                Some(_) => Ok(()),
            }
        };
        match &t.status {
            Status::Compensated(By::Cyclops) | Status::Reported { .. } => Ok(()),
            Status::Compensated(By::Board { setting }) => {
                let fat = format!("{sat}.setting");
                match self.f.settings.iter().find(|s| s.id == *setting) {
                    None => fail(
                        Rule::ReferencesResolve,
                        &fat,
                        format!("no setting {setting:?}"),
                    ),
                    Some(s) if s.state.state != SettingStep::Validated => Err(form(
                        "§ 5.2",
                        &fat,
                        format!(
                            "compensated by the board cites a setting validated, not {}",
                            s.state.state.name()
                        ),
                    )),
                    Some(_) => Ok(()),
                }
            }
            Status::Compensated(By::Prescription { prescription: p }) => {
                prescription(p, PrescriptionStep::Applied, "prescription")
            }
            Status::Prescribed { prescription: p } => {
                prescription(p, PrescriptionStep::Proposed, "prescription")
            }
            Status::NotIdentifiable {
                confounded_with,
                needs,
            } => {
                if confounded_with.is_empty() {
                    return Err(form(
                        "§ 5.2",
                        &format!("{sat}.confounded_with"),
                        "an empty list",
                    ));
                }
                for (i, c) in confounded_with.iter().enumerate() {
                    let cat = format!("{sat}.confounded_with[{i}]");
                    match c {
                        Confound::Term { term } => {
                            self.term_exists(term, &format!("{cat}.term"))?
                        }
                        Confound::Effect { effect } => self.open(
                            matches!(effect, EffectCode::Unknown(_)).then(|| effect.name()),
                            &format!("{cat}.effect"),
                        )?,
                    }
                }
                self.needs(needs, &sat)
            }
            Status::NotMeasured { needs } => self.needs(needs, &sat),
        }
    }

    fn needs(&self, needs: &[Need], sat: &str) -> R {
        if needs.is_empty() {
            return Err(form("§ 5.2", &format!("{sat}.needs"), "an empty list"));
        }
        for (i, n) in needs.iter().enumerate() {
            let nat = format!("{sat}.needs[{i}]");
            match n {
                Need::Protocol { protocol } => {
                    self.nonempty(protocol, "§ 5.2", &format!("{nat}.protocol"))?
                }
                Need::Coverage { pier_side } if *pier_side == PierSide::None => {
                    return Err(form(
                        "§ 5.2",
                        &format!("{nat}.pier_side"),
                        "a side that is missing is east or west",
                    ));
                }
                Need::Unknown { kind } => self.open(Some(kind), &format!("{nat}.kind"))?,
                Need::Sensor { .. } | Need::Coverage { .. } | Need::Sky => {}
            }
        }
        Ok(())
    }

    /// Which fields a status has (§ 5.1; rule 1). That a term `not_measured` or
    /// `not_identifiable` carries no number is held by the decoder, before it reads them: every
    /// fiche, written or read, goes through it.
    fn presence(&self, t: &Term, at: &str) -> R {
        let state = t.status.name();
        if !t.status.is_measured() {
            return match (&t.status, t.provenance.is_some()) {
                (Status::NotMeasured { .. }, true) => Err(form(
                    "§ 5.1",
                    &format!("{at}.provenance"),
                    "a term not measured has no provenance",
                )),
                (Status::NotIdentifiable { .. }, false) => fail(
                    Rule::NoDefault,
                    &format!("{at}.provenance"),
                    "a term not identifiable has its provenance",
                ),
                _ => Ok(()),
            };
        }
        for (key, present) in [
            ("value", t.value.is_some()),
            ("effect", t.effect.is_some()),
            ("provenance", t.provenance.is_some()),
            ("validity", t.validity.is_some()),
        ] {
            if !present {
                return fail(
                    Rule::NoDefault,
                    &format!("{at}.{key}"),
                    format!("a term {state} has its {key}"),
                );
            }
        }
        match (&t.status, t.remaining.is_some()) {
            (Status::Compensated(_), false) => fail(
                Rule::NoDefault,
                &format!("{at}.remaining"),
                "a term compensated has its remaining",
            ),
            (Status::Prescribed { .. } | Status::Reported { .. }, true) => Err(form(
                "§ 5.1",
                &format!("{at}.remaining"),
                "a remaining under compensated only",
            )),
            _ => Ok(()),
        }
    }

    fn value(&self, t: &Term, v: &TermValue, at: &str) -> R {
        let matches_kind = matches!(
            (&t.kind, v),
            (Kind::Ratio, TermValue::Ratio(_))
                | (Kind::Line, TermValue::Line(_))
                | (Kind::FullStepError, TermValue::FullStepError(_))
                | (Kind::Stiffness, TermValue::Stiffness(_))
                | (Kind::Backlash, TermValue::Backlash(_))
                | (Kind::Resonance, TermValue::Resonance(_))
                | (Kind::GeometricResidual, TermValue::GeometricResidual(_))
                | (Kind::Unknown(_), TermValue::Unread)
        );
        if !matches_kind {
            return Err(form(
                "§ 6",
                at,
                format!("not the value of a {}", t.kind.name()),
            ));
        }
        match v {
            TermValue::Ratio(r) => self.mesure(
                &r.motor_turns_per_axis_turn,
                &format!("{at}.motor_turns_per_axis_turn"),
            ),
            TermValue::Line(l) => {
                self.mesure(&l.k, &format!("{at}.k"))?;
                self.mesure(&l.amplitude_rad, &format!("{at}.amplitude_rad"))?;
                self.phase(&l.phase_rad, &l.phase_origin, at)?;
                if let Some(n) = &l.nonrepeatable_rad {
                    self.mesure(n, &format!("{at}.nonrepeatable_rad"))?;
                }
                Ok(())
            }
            TermValue::FullStepError(fs) => {
                if fs.points.is_empty() {
                    return Err(form("§ 6.3", &format!("{at}.points"), "an empty list"));
                }
                for (i, p) in fs.points.iter().enumerate() {
                    let pat = format!("{at}.points[{i}]");
                    if p.harmonics.is_empty() {
                        return Err(form("§ 6.3", &format!("{pat}.harmonics"), "an empty list"));
                    }
                    for (j, h) in p.harmonics.iter().enumerate() {
                        let hat = format!("{pat}.harmonics[{j}]");
                        self.mesure(&h.k, &format!("{hat}.k"))?;
                        self.mesure(&h.amplitude_rad, &format!("{hat}.amplitude_rad"))?;
                        self.phase(&h.phase_rad, &h.phase_origin, &hat)?;
                    }
                }
                Ok(())
            }
            TermValue::Stiffness(s) => {
                for (side, sp) in [("positive", &s.positive), ("negative", &s.negative)] {
                    self.mesure(
                        &sp.soft_n_m_per_rad,
                        &format!("{at}.{side}.soft_n_m_per_rad"),
                    )?;
                    self.mesure(
                        &sp.hard_n_m_per_rad,
                        &format!("{at}.{side}.hard_n_m_per_rad"),
                    )?;
                    self.mesure(
                        &sp.hard_threshold_n_m,
                        &format!("{at}.{side}.hard_threshold_n_m"),
                    )?;
                }
                Ok(())
            }
            TermValue::Backlash(b) => {
                self.mesure(&b.lost_motion_rad, &format!("{at}.lost_motion_rad"))?;
                self.mesure(&b.hysteresis_rad, &format!("{at}.hysteresis_rad"))?;
                self.open(
                    matches!(b.signature, Signature::Unknown(_)).then(|| b.signature.name()),
                    &format!("{at}.signature"),
                )
            }
            TermValue::Resonance(r) => {
                self.mesure(&r.frequency_hz, &format!("{at}.frequency_hz"))?;
                self.mesure(&r.damping_ratio, &format!("{at}.damping_ratio"))
            }
            TermValue::GeometricResidual(g) => self.grid(g, at),
            TermValue::Unread => Ok(()),
        }
    }

    fn phase(&self, phase: &Mesure, origin: &PhaseOrigin, at: &str) -> R {
        self.mesure(phase, &format!("{at}.phase_rad"))?;
        let pi = std::f64::consts::PI;
        if !(phase.est > -pi && phase.est <= pi) {
            return Err(form(
                "§ 6.2",
                &format!("{at}.phase_rad.est"),
                "a phase is in (−π, π]",
            ));
        }
        if let PhaseOrigin::Session { recording } = origin {
            self.recording_exists(recording, &format!("{at}.phase_origin.recording"))?;
        }
        Ok(())
    }

    fn grid(&self, g: &GeometricValue, at: &str) -> R {
        let sides: &[PierSide] = match self.f.mount.family {
            Family::Eq => &[PierSide::East, PierSide::West],
            Family::Altaz => &[PierSide::None],
        };
        if !sides.contains(&g.pier_side) {
            return Err(form(
                "§ 6.7",
                &format!("{at}.pier_side"),
                format!(
                    "{} is not a side of the family {}",
                    g.pier_side.name(),
                    self.f.mount.family.name()
                ),
            ));
        }
        for (key, nodes) in [
            ("axis1_nodes_rad", &g.axis1_nodes_rad),
            ("axis2_nodes_rad", &g.axis2_nodes_rad),
        ] {
            if nodes.len() < 2 || nodes.windows(2).any(|w| w[0] >= w[1]) {
                return Err(form(
                    "§ 6.7",
                    &format!("{at}.{key}"),
                    "at least two nodes, strictly increasing",
                ));
            }
        }
        if g.residual_rad.len() != g.axis1_nodes_rad.len()
            || g.residual_rad
                .iter()
                .any(|row| row.len() != g.axis2_nodes_rad.len())
        {
            return Err(form(
                "§ 6.7",
                &format!("{at}.residual_rad"),
                "one measure for each node of the grid",
            ));
        }
        for (i, row) in g.residual_rad.iter().enumerate() {
            for (j, m) in row.iter().enumerate() {
                self.mesure(m, &format!("{at}.residual_rad[{i}][{j}]"))?;
            }
        }
        Ok(())
    }

    /// The forms of § 5.3, and the verdict's consistency with the status (§ 5.2) and the lineage:
    /// read, not recomputed.
    fn effect(&self, t: &Term, e: &Effect, at: &str, entry: bool) -> R {
        if !(e.sky_peak_rad >= 0.0 && e.sky_rms_rad >= 0.0 && e.sky_rms_rad <= e.sky_peak_rad) {
            return Err(form("§ 5.3", at, "0 ≤ sky_rms_rad ≤ sky_peak_rad"));
        }
        match (&e.pixels, &self.f.lineage.imaging) {
            (Pixels::Computed { peak }, Imaging::Given { .. }) if *peak >= 0.0 => {}
            (Pixels::Computed { .. }, Imaging::Given { .. }) => {
                return Err(form("§ 5.3", &format!("{at}.pixels.peak"), "a peak is ≥ 0"));
            }
            (Pixels::NoScale, Imaging::None) => {}
            _ => {
                return Err(form(
                    "§ 5.3",
                    &format!("{at}.pixels"),
                    "computed if and only if lineage.imaging is given",
                ));
            }
        }
        let budget_kind = match t.kind {
            Kind::GeometricResidual => BudgetKind::Pointing,
            Kind::Unknown(_) => return Ok(()),
            _ => BudgetKind::Holding,
        };
        let given = match budget_kind {
            BudgetKind::Holding => matches!(self.f.lineage.budget.holding, Holding::Given { .. }),
            BudgetKind::Pointing => {
                matches!(self.f.lineage.budget.pointing, Pointing::Given { .. })
            }
        };
        let vat = format!("{at}.verdict");
        match (&e.verdict, given) {
            (Verdict::NoBudget, false) => Ok(()),
            (Verdict::Judged { budget, result }, true) => {
                if *budget != budget_kind {
                    return Err(form(
                        "§ 5.3",
                        &format!("{vat}.budget"),
                        format!(
                            "a {} is judged against the {}",
                            t.kind.name(),
                            budget_kind.name()
                        ),
                    ));
                }
                // The entry criterion (§ 5.2), on the effect only, not on what remains of it.
                if entry {
                    let want = match &t.status {
                        Status::Compensated(_) | Status::Prescribed { .. } => {
                            Some(Comparison::Above)
                        }
                        Status::Reported {
                            why: Why::BelowBudget,
                        } => Some(Comparison::Within),
                        _ => None,
                    };
                    if let Some(want) = want
                        && *result != want
                    {
                        return Err(form(
                            "§ 5.2",
                            &format!("{vat}.result"),
                            format!("a term {} is {} its budget", t.status.name(), want.name()),
                        ));
                    }
                }
                Ok(())
            }
            _ => Err(form(
                "§ 5.3",
                &vat,
                "judged if and only if its budget is given in the lineage",
            )),
        }
    }

    fn provenance(&self, p: &Provenance, at: &str) -> R {
        if p.recordings.is_empty() {
            return Err(form("§ 5.4", &format!("{at}.recordings"), "an empty list"));
        }
        for (i, r) in p.recordings.iter().enumerate() {
            self.recording_exists(r, &format!("{at}.recordings[{i}]"))?;
        }
        self.nonempty(&p.protocol, "§ 5.4", &format!("{at}.protocol"))?;
        if p.sources.is_empty() {
            return Err(form("§ 5.4", &format!("{at}.sources"), "an empty list"));
        }
        for (i, s) in p.sources.iter().enumerate() {
            if let Source::Unknown { kind } = s {
                self.open(Some(kind), &format!("{at}.sources[{i}].kind"))?;
            }
        }
        Ok(())
    }

    fn validity(&self, t: &Term, v: &Validity, at: &str) -> R {
        for (i, d) in v.depends_on.iter().enumerate() {
            let dat = format!("{at}.depends_on[{i}]");
            self.open(
                matches!(d.variable, Variable::Unknown(_)).then(|| d.variable.name()),
                &format!("{dat}.variable"),
            )?;
            if v.depends_on[..i]
                .iter()
                .any(|e| e.variable == d.variable && e.axis == d.axis)
            {
                return Err(form("§ 5.5", &dat, "a variable twice"));
            }
            if let Some(per_axis) = d.variable.per_axis()
                && per_axis != d.axis.is_some()
            {
                return Err(form(
                    "§ 5.5",
                    &format!("{dat}.axis"),
                    format!(
                        "{} is {}per axis: its axis is {}",
                        d.variable.name(),
                        if per_axis { "" } else { "not " },
                        if per_axis { "required" } else { "absent" }
                    ),
                ));
            }
            let mat = format!("{dat}.at_measure");
            let form_of = d.variable.form();
            match &d.at_measure {
                AtMeasure::Unknown => {}
                AtMeasure::Unread => {
                    if self.strict && !matches!(d.variable, Variable::Unknown(_)) {
                        return Err(form(
                            "§ 5.5",
                            &mat,
                            format!(
                                "the form of {} is not fixed in the format 1.0: it is unknown at the measure (§ 14)",
                                d.variable.name()
                            ),
                        ));
                    }
                }
                AtMeasure::Equals(value) => {
                    self.config_value(form_of, value, &format!("{mat}.equals"))?
                }
                AtMeasure::OneOf(values) => {
                    if values.is_empty() {
                        return Err(form("§ 5.5", &format!("{mat}.one_of"), "an empty list"));
                    }
                    for (j, value) in values.iter().enumerate() {
                        self.config_value(form_of, value, &format!("{mat}.one_of[{j}]"))?;
                    }
                }
                AtMeasure::Range { min, max } => {
                    if form_of != Some(Form::Number) {
                        return Err(form(
                            "§ 5.5",
                            &format!("{mat}.range"),
                            "a range for a variable whose value is a number",
                        ));
                    }
                    if min > max {
                        return Err(form("§ 5.5", &format!("{mat}.range"), "min after max"));
                    }
                }
            }
        }
        // The dependencies each kind declares at least (§ 5.5).
        let floor: &[Variable] = match t.kind {
            Kind::Line => &[Variable::Reversed, Variable::Load],
            Kind::FullStepError => &[
                Variable::Current,
                Variable::Microsteps,
                Variable::StepsPerTurn,
                Variable::Silent,
                Variable::Chopper,
                Variable::PhaseTable,
                Variable::Driver,
                Variable::Temperature,
            ],
            Kind::Stiffness => &[Variable::Load, Variable::Temperature],
            Kind::Backlash => &[
                Variable::BacklashSetting,
                Variable::Reversed,
                Variable::Load,
            ],
            Kind::Resonance => &[Variable::Load, Variable::Optics, Variable::Camera],
            Kind::GeometricResidual => &[
                Variable::Optics,
                Variable::Camera,
                Variable::Finder,
                Variable::Load,
                Variable::Temperature,
            ],
            Kind::Ratio => &[Variable::Reduction, Variable::StepsPerTurn],
            Kind::Unknown(_) => &[],
        };
        for variable in floor {
            let axis = variable.per_axis().unwrap_or(false).then_some(t.axis);
            if !v
                .depends_on
                .iter()
                .any(|d| d.variable == *variable && d.axis == axis)
            {
                return Err(form(
                    "§ 5.5",
                    &format!("{at}.depends_on"),
                    format!(
                        "a {} depends at least on {}{}",
                        t.kind.name(),
                        variable.name(),
                        axis.map(|a| format!(" of {}", a.name()))
                            .unwrap_or_default()
                    ),
                ));
            }
        }
        Ok(())
    }

    /// The decoder reads a value in the form of its variable; what is left to check is the text of
    /// a phase table.
    fn config_value(&self, form_of: Option<Form>, value: &ConfigValue, at: &str) -> R {
        if form_of == Some(Form::PhaseTable) && !phase_table(value) {
            return Err(form(
                "§ 5.5",
                at,
                "a phase table is \"none\" or a SHA-256 sum",
            ));
        }
        Ok(())
    }

    /// § 2, rule 1: every kind on every axis, and every line the chain expects (§ 6.2).
    fn completeness(&self, required: &[Kind]) -> R {
        for axis in [Axis::Axis1, Axis::Axis2] {
            let terms: Vec<&Term> = self.f.terms.iter().filter(|t| t.axis == axis).collect();
            for kind in required {
                if !terms.iter().any(|t| t.kind == *kind) {
                    return fail(
                        Rule::NoAbsentTerm,
                        "terms",
                        format!(
                            "{} has no term {}: absence is not a value, write it not_measured",
                            axis.name(),
                            kind.name()
                        ),
                    );
                }
            }
            let Some(stages) = &self.f.axes.get(axis).chain.stages else {
                continue;
            };
            let line_on = |stage: &str, part: &Part, harmonic: Option<u64>| {
                terms.iter().any(|t| {
                    t.kind == Kind::Line
                        && matches!(&t.attachment, Some(Attachment::Attached { stage: s, line: Some(l) })
                            if s == stage && l.part == *part && harmonic.is_none_or(|h| l.harmonic == h))
                })
            };
            for s in stages {
                if !line_on(&s.id, &Part::InputShaft, Some(1)) {
                    return fail(
                        Rule::NoAbsentTerm,
                        "terms",
                        format!(
                            "{}: no line of the input shaft of {} (its first harmonic), which the chain expects",
                            axis.name(),
                            s.id
                        ),
                    );
                }
                if s.stage_type == StageType::Harmonic && !line_on(&s.id, &Part::Wave, None) {
                    return fail(
                        Rule::NoAbsentTerm,
                        "terms",
                        format!(
                            "{}: no line of the wave of {}, which the chain expects",
                            axis.name(),
                            s.id
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------ § 7

    fn justification(&self, terms: &[String], section: &'static str, at: &str) -> R {
        if terms.is_empty() {
            return Err(form(section, at, "an empty list"));
        }
        for (i, t) in terms.iter().enumerate() {
            self.term_exists(t, &format!("{at}[{i}]"))?;
        }
        Ok(())
    }

    fn history<S: Copy + PartialEq>(
        &self,
        state: S,
        history: &[HistoryEntry<S>],
        section: &'static str,
        at: &str,
    ) -> R {
        let Some(last) = history.last() else {
            return Err(form(section, &format!("{at}.history"), "an empty list"));
        };
        if last.state != state {
            return Err(form(
                section,
                &format!("{at}.history"),
                "its last entry is its state",
            ));
        }
        for (i, e) in history.iter().enumerate() {
            self.at(&e.at, &format!("{at}.history[{i}].at"))?;
        }
        Ok(())
    }

    fn at(&self, a: &At, at: &str) -> R {
        match a {
            At::Recording { recording } => {
                self.recording_exists(recording, &format!("{at}.recording"))
            }
            At::ThisVersion | At::Version { .. } => Ok(()),
        }
    }

    fn prescription(&self, p: &Prescription, at: &str) -> R {
        match &p.action {
            Action::ImbalanceMass { torque_sign, .. } if !matches!(torque_sign, 1 | -1) => {
                return Err(form(
                    "§ 7",
                    &format!("{at}.action.torque_sign"),
                    "torque_sign is 1 or -1",
                ));
            }
            Action::Unknown { kind } => {
                self.open(Some(kind), &format!("{at}.action.kind"))?;
            }
            _ => {}
        }
        self.justification(
            &p.justification.terms,
            "§ 7",
            &format!("{at}.justification.terms"),
        )?;
        self.history(
            p.state.state,
            &p.state.history,
            "§ 7",
            &format!("{at}.state"),
        )
    }

    // ------------------------------------------------------------------------------------ § 8

    fn board_value(&self, s: &Setting, value: &BoardValue, at: &str) -> R {
        // The decoder reads a value in the form of its kind; what is left to check is the text of
        // a phase table, and a form the format does not fix.
        match (s.kind.form(), value) {
            (Some(Form::PhaseTable), BoardValue::Known(v)) if !phase_table(v) => Err(form(
                "§ 8",
                at,
                "a phase table is \"none\" or a SHA-256 sum",
            )),
            (Some(_), _) => Ok(()),
            (None, _) if self.strict => Err(form(
                "§ 8",
                at,
                format!(
                    "the form of a {} is not fixed in the format 1.0 (§ 14)",
                    s.kind.name()
                ),
            )),
            (None, _) => Ok(()),
        }
    }

    fn setting(&self, s: &Setting, at: &str) -> R {
        self.open(
            matches!(s.kind, SettingKind::Unknown(_)).then(|| s.kind.name()),
            &format!("{at}.kind"),
        )?;
        self.board_value(s, &s.board_value, &format!("{at}.board_value"))?;
        self.board_value(s, &s.previous, &format!("{at}.previous"))?;
        let jat = format!("{at}.justification");
        self.justification(&s.justification.terms, "§ 8", &format!("{jat}.terms"))?;
        let eat = format!("{jat}.evidence");
        match &s.justification.evidence {
            Evidence::Measured {
                measured_key,
                measured,
                resolution_key,
                resolution,
            } => {
                let suffix = |key: &str, prefix: &str| {
                    key.strip_prefix(prefix).is_some_and(|u| {
                        !u.is_empty()
                            && u.bytes()
                                .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
                    })
                };
                if !suffix(measured_key, "measured_") || !suffix(resolution_key, "resolution_") {
                    return Err(form("§ 8", &eat, "measured_<unit> and resolution_<unit>"));
                }
                self.mesure(measured, &format!("{eat}.{measured_key}"))?;
                if resolution.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                    return Err(form(
                        "§ 8",
                        &format!("{eat}.{resolution_key}"),
                        "a resolution is strictly positive",
                    ));
                }
            }
            Evidence::Compared { candidates } => {
                if candidates.is_empty() {
                    return Err(form("§ 8", &format!("{eat}.candidates"), "an empty list"));
                }
                for (i, c) in candidates.iter().enumerate() {
                    let cat = format!("{eat}.candidates[{i}]");
                    self.board_value(s, &c.board_value, &format!("{cat}.board_value"))?;
                    self.mesure(&c.sky_rms_rad, &format!("{cat}.sky_rms_rad"))?;
                }
            }
        }
        let sat = format!("{at}.state");
        self.history(s.state.state, &s.state.history, "§ 8", &sat)?;
        match (s.state.state, &s.state.previous_restored) {
            (SettingStep::Refused, None) => fail(
                Rule::NoDefault,
                &format!("{sat}.previous_restored"),
                "a refused setting says whether its previous value was read back",
            ),
            (SettingStep::Refused, Some(Restored::ReadBack { at: a })) => {
                self.at(a, &format!("{sat}.previous_restored.at"))
            }
            (SettingStep::Refused, Some(Restored::NotReadBack)) => Ok(()),
            (_, Some(_)) => Err(form(
                "§ 8",
                &format!("{sat}.previous_restored"),
                "under refused only",
            )),
            (_, None) => Ok(()),
        }
    }
}

fn phase_table(value: &ConfigValue) -> bool {
    matches!(value, ConfigValue::Text(t) if t == "none" || Sha256::parse(t).is_some())
}

fn unique<'a>(list: &str, ids: impl Iterator<Item = &'a str> + Clone) -> R {
    for (i, id) in ids.clone().enumerate() {
        if ids.clone().take(i).any(|other| other == id) {
            return fail(
                Rule::Identifiers,
                &format!("{list}[{i}].id"),
                format!("{id:?} twice: an identifier is unique"),
            );
        }
    }
    Ok(())
}

fn sorted<'a>(list: &str, ids: impl Iterator<Item = &'a str>) -> R {
    let ids: Vec<&str> = ids.collect();
    match ids.windows(2).position(|w| w[0] > w[1]) {
        Some(i) => Err(form(
            "§ 10.3",
            &format!("{list}[{}].id", i + 1),
            format!("the {list} are sorted by id"),
        )),
        None => Ok(()),
    }
}

/// `YYYY-MM-DDTHH:MM:SS[.fff]Z`, its fields in range.
fn iso_utc(t: &str) -> bool {
    let b = t.as_bytes();
    let digits = |r: std::ops::Range<usize>| {
        b.get(r.clone())
            .is_some_and(|s| s.iter().all(u8::is_ascii_digit))
    };
    let num = |r: std::ops::Range<usize>| t[r].parse::<u32>().unwrap_or(u32::MAX);
    if b.len() < 20
        || !digits(0..4)
        || b[4] != b'-'
        || !digits(5..7)
        || b[7] != b'-'
        || !digits(8..10)
        || b[10] != b'T'
        || !digits(11..13)
        || b[13] != b':'
        || !digits(14..16)
        || b[16] != b':'
        || !digits(17..19)
        || b[b.len() - 1] != b'Z'
    {
        return false;
    }
    let fraction = &b[19..b.len() - 1];
    if !fraction.is_empty()
        && (fraction[0] != b'.'
            || fraction.len() < 2
            || !fraction[1..].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    (1..=12).contains(&num(5..7))
        && (1..=31).contains(&num(8..10))
        && num(11..13) <= 23
        && num(14..16) <= 59
        && num(17..19) <= 60
}

#[cfg(test)]
mod tests {
    use super::iso_utc;

    #[test]
    fn an_utc_time_is_iso_8601_to_the_letter() {
        for good in [
            "2026-11-02T19:41:07Z",
            "2026-11-02T19:41:07.5Z",
            "2026-11-02T19:41:07.250000Z",
            "2026-01-01T00:00:00Z",
            "2026-12-31T23:59:60Z",
        ] {
            assert!(iso_utc(good), "{good}");
        }
        for bad in [
            "",
            "2026-11-02T19:41:07",
            "2026-11-02T19:41:7Z",
            "2026-11-02 19:41:07Z",
            "2026/11-02T19:41:07Z",
            "2026-11/02T19:41:07Z",
            "2026-11-02T19-41:07Z",
            "2026-11-02T19:41-07Z",
            "x026-11-02T19:41:07Z",
            "2026-x1-02T19:41:07Z",
            "2026-11-x2T19:41:07Z",
            "2026-11-02Tx9:41:07Z",
            "2026-11-02T19:x1:07Z",
            "2026-11-02T19:41:x7Z",
            "2026-11-02T19:41:07+",
            "2026-11-02T19:41:07.Z",
            "2026-11-02T19:41:07,5Z",
            "2026-11-02T19:41:07.5xZ",
            "2026-00-02T19:41:07Z",
            "2026-13-02T19:41:07Z",
            "2026-11-00T19:41:07Z",
            "2026-11-32T19:41:07Z",
            "2026-11-02T24:41:07Z",
            "2026-11-02T19:60:07Z",
            "2026-11-02T19:41:61Z",
            "2026-11-02T19:41:07+01:00",
        ] {
            assert!(!iso_utc(bad), "{bad}");
        }
    }
}
