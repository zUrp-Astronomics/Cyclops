//! What a reader judges of a term (§ 5.5) and of a phase (§ 6.2): the same judgement for every
//! reader; § 9 says what each makes of it.

use crate::model::*;

/// The current values of the configuration variables, as their sources publish them. A variable
/// without a value here is « current value unknown ».
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Configuration {
    values: Vec<(Variable, Option<Axis>, ConfigValue)>,
}

impl Configuration {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the current value of `variable` (on `axis`, for a variable per axis).
    pub fn set(&mut self, variable: Variable, axis: Option<Axis>, value: ConfigValue) {
        match self
            .values
            .iter_mut()
            .find(|(v, a, _)| *v == variable && *a == axis)
        {
            Some(entry) => entry.2 = value,
            None => self.values.push((variable, axis, value)),
        }
    }

    /// The current value of `variable` on `axis`, if its source gave one.
    pub fn get(&self, variable: &Variable, axis: Option<Axis>) -> Option<&ConfigValue> {
        self.values
            .iter()
            .find(|(v, a, _)| v == variable && *a == axis)
            .map(|(_, _, value)| value)
    }
}

/// Why a dependency takes a term out of its domain.
#[derive(Clone, Debug, PartialEq)]
pub enum Departure {
    /// The current value is not the one at the measure (point 1).
    Changed {
        variable: Variable,
        axis: Option<Axis>,
        current: ConfigValue,
    },
    /// Known at the measure, the current value is not known (point 2): it is not supposed
    /// unchanged.
    CurrentUnknown {
        variable: Variable,
        axis: Option<Axis>,
    },
    /// A variable this reader does not know (point 4), or a value at the measure in a form it does
    /// not read: it cannot verify it.
    CannotVerify {
        variable: Variable,
        axis: Option<Axis>,
    },
}

/// A term's domain under a configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judgement {
    /// Each dependency that takes the term out of its domain.
    pub departures: Vec<Departure>,
    /// The dependencies `unknown` at the measure: not verified (point 3), shown so.
    pub unverified: Vec<(Variable, Option<Axis>)>,
}

impl Judgement {
    /// In its domain: no dependency takes it out.
    pub fn in_domain(&self) -> bool {
        self.departures.is_empty()
    }
}

impl Term {
    /// Whether the term is in its domain under `now` (§ 5.5, « Ce qu'un lecteur juge »). A term
    /// with no validity (`not_measured`, `not_identifiable`) has nothing to judge. The region of a
    /// `geometric_residual`'s nodes and its side of the meridian are its reader's to judge, at a
    /// posture.
    pub fn judge(&self, now: &Configuration) -> Judgement {
        let mut j = Judgement::default();
        let Some(validity) = &self.validity else {
            return j;
        };
        for d in &validity.depends_on {
            let (variable, axis) = (d.variable.clone(), d.axis);
            if matches!(d.variable, Variable::Unknown(_)) {
                j.departures
                    .push(Departure::CannotVerify { variable, axis });
                continue;
            }
            let holds = |current: &ConfigValue| match &d.at_measure {
                AtMeasure::Equals(v) => v == current,
                AtMeasure::OneOf(vs) => vs.contains(current),
                AtMeasure::Range { min, max } => {
                    matches!(current, ConfigValue::Number(x) if min <= x && x <= max)
                }
                AtMeasure::Unknown | AtMeasure::Unread => true,
            };
            match (&d.at_measure, now.get(&d.variable, d.axis)) {
                (AtMeasure::Unknown, _) => j.unverified.push((variable, axis)),
                (AtMeasure::Unread, _) => {
                    j.departures
                        .push(Departure::CannotVerify { variable, axis });
                }
                (_, None) => j
                    .departures
                    .push(Departure::CurrentUnknown { variable, axis }),
                (_, Some(current)) if !holds(current) => j.departures.push(Departure::Changed {
                    variable,
                    axis,
                    current: current.clone(),
                }),
                _ => {}
            }
        }
        j
    }
}

/// The origin of the motor angle a reader holds, to which it would apply a phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AngleOrigin<'a> {
    /// The angle of a recording, replayed: the SHA-256 sum of its bytes.
    Recording(&'a Sha256),
    /// The angle of a session that is none of the fiche's recordings: a live session.
    Elsewhere,
    /// The driver's electrical phase, when the board publishes it (`0007`).
    Electrical,
}

impl PhaseOrigin {
    /// Whether a phase at this origin may be applied to a reader's motor angle (§ 6.2): a
    /// `session` phase only to the angle of its own recording, an `electrical` one only to an
    /// electrical angle. Otherwise the reader keeps k and the amplitude and holds the phase
    /// unknown.
    pub fn applies(&self, lineage: &Lineage, reader: AngleOrigin<'_>) -> bool {
        match (self, reader) {
            (PhaseOrigin::Session { recording }, AngleOrigin::Recording(sum)) => lineage
                .recordings
                .iter()
                .any(|r| r.id == *recording && r.sha256 == *sum),
            (PhaseOrigin::Electrical, AngleOrigin::Electrical) => true,
            _ => false,
        }
    }
}
