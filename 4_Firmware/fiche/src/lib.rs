//! The fiche of the mount — the format `7_Docs/contrat-fiche.md` writes, ring 1, without policy.
//!
//! - [`encode`] writes a [`Fiche`] in its bytes (§ 10.3), after reading them back and checking
//!   them against the rules (§ 2): it never gives bytes a reader would refuse.
//! - [`decode`] reads a version's bytes with the conduct of § 10.4: another format or another
//!   major is refused whole (`fiche_incompatible`); a later minor is read, its unknown fields
//!   ignored and its unknown values kept as such; an older minor is read, a kind it did not know
//!   being `not_measured`; a fiche that breaks a rule of § 2 is refused whole (`fiche_invalid`),
//!   with the rule.
//! - [`write`] keeps a version and the pointer to it under a directory, atomically (§ 11);
//!   [`read_current`] reads the current version of a mount, with its reason when it cannot.
//! - [`Term::judge`] says whether a term is in its domain under the current configuration
//!   (§ 5.5); [`PhaseOrigin::applies`] whether a phase may be applied to a reader's motor angle
//!   (§ 6.2).
//!
//! It reads and writes the files it is named, nothing else: no socket, no clock, no thread.

mod decode;
mod domain;
mod encode;
mod json;
mod model;
mod store;
mod validate;

use std::fmt;

pub use domain::{AngleOrigin, Configuration, Departure, Judgement};
pub use model::*;
pub use store::{Step, WriteError, Written, read_current, write};

/// What a fiche is: the value of its `format`.
pub const FORMAT: &str = "cyclops-fiche";
/// The version of the format this crate reads and writes.
pub const FORMAT_VERSION: &str = "1.0";
/// The `format` of the pointer to the current version (§ 11).
pub const POINTER_FORMAT: &str = "cyclops-fiche-current";

pub(crate) const MAJOR: u32 = 1;
pub(crate) const MINOR: u32 = 0;

/// Why a reader has no fiche (§ 11): the names to publish.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// No pointer: no fiche for this mount.
    Absent,
    /// The sum does not match, the JSON does not read, a designated version is not there.
    Corrupt,
    /// Another format, or another major (§ 10.4).
    Incompatible,
    /// A rule of § 2 (or a form of the contract's tables) is broken.
    Invalid,
}

impl Reason {
    /// Its name, as a reader publishes it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Reason::Absent => "fiche_absent",
            Reason::Corrupt => "fiche_corrupt",
            Reason::Incompatible => "fiche_incompatible",
            Reason::Invalid => "fiche_invalid",
        }
    }
}

/// The rule a refused fiche breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    /// § 2, rule 1: a term `not_measured` or `not_identifiable` has no `value`, `effect`,
    /// `remaining` nor `validity`.
    NoNumberWhenNotMeasured,
    /// § 2, rule 1: `null` appears nowhere.
    NoNull,
    /// § 2, rule 1: absence is not a value — every kind on every axis, every expected line.
    NoAbsentTerm,
    /// § 2, rule 1: a required field absent is not completed by a default.
    NoDefault,
    /// § 2, rule 2: a measure carries its uncertainty, `sigma` strictly positive.
    MeasureHasUncertainty,
    /// § 2, rule 3: the numbers are finite.
    FiniteNumbers,
    /// § 2, rule 4: identifiers — a term's begins with its axis; each is unique.
    Identifiers,
    /// § 2, rule 5: every reference resolves in the same version.
    ReferencesResolve,
    /// § 2, rule 6: a closed list has no other value; an open one, none other at this minor.
    Lists,
    /// A form of the contract's tables, at the section given.
    Form(&'static str),
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rule::NoNumberWhenNotMeasured => {
                f.write_str("§ 2, rule 1 (not measured is never zero: no number)")
            }
            Rule::NoNull => f.write_str("§ 2, rule 1 (null appears nowhere)"),
            Rule::NoAbsentTerm => f.write_str("§ 2, rule 1 (absence is not a value)"),
            Rule::NoDefault => f.write_str("§ 2, rule 1 (no default for a missing field)"),
            Rule::MeasureHasUncertainty => {
                f.write_str("§ 2, rule 2 (a measure has its uncertainty)")
            }
            Rule::FiniteNumbers => f.write_str("§ 2, rule 3 (the numbers are finite)"),
            Rule::Identifiers => f.write_str("§ 2, rule 4 (identifiers)"),
            Rule::ReferencesResolve => f.write_str("§ 2, rule 5 (every reference resolves)"),
            Rule::Lists => f.write_str("§ 2, rule 6 (open and closed lists)"),
            Rule::Form(section) => write!(f, "{section} (the form of the field)"),
        }
    }
}

/// A refused fiche: the reason a reader publishes, the rule broken when it is `Invalid`, where,
/// and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub reason: Reason,
    pub rule: Option<Rule>,
    /// The path of the field in the document (`terms[3].status`), empty for the whole.
    pub at: String,
    pub detail: String,
}

impl Refusal {
    pub(crate) fn new(reason: Reason, at: &str, detail: impl Into<String>) -> Self {
        Refusal {
            reason,
            rule: None,
            at: at.to_owned(),
            detail: detail.into(),
        }
    }

    pub(crate) fn invalid(rule: Rule, at: &str, detail: impl Into<String>) -> Self {
        Refusal {
            reason: Reason::Invalid,
            rule: Some(rule),
            at: at.to_owned(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason.as_str())?;
        if let Some(rule) = &self.rule {
            write!(f, ": {rule}")?;
        }
        if !self.at.is_empty() {
            write!(f, ": at {}", self.at)?;
        }
        write!(f, ": {}", self.detail)
    }
}

impl std::error::Error for Refusal {}

/// A fiche as a reader read it.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub fiche: Fiche,
    /// The minor of its `format_version`: later than this crate's, its unknown fields were
    /// ignored; earlier, the kinds it did not know are `not_measured` ([`Reading::kind_on`]).
    pub minor: u32,
    /// The kinds this reader knows that the fiche's minor did not.
    pub kinds_after_its_format: Vec<Kind>,
}

/// The terms of a kind on an axis, as a reader takes them.
#[derive(Debug, PartialEq)]
pub enum KindOnAxis<'a> {
    /// The terms the fiche carries.
    Terms(Vec<&'a Term>),
    /// The fiche's minor did not know the kind: for the reader, it is `not_measured` (§ 10.4,
    /// point 3) — it was not part of the catalogue, it is not zero.
    NotMeasured,
}

impl Reading {
    /// The terms of `kind` on `axis`.
    pub fn kind_on(&self, axis: Axis, kind: &Kind) -> KindOnAxis<'_> {
        if self.kinds_after_its_format.contains(kind) {
            return KindOnAxis::NotMeasured;
        }
        KindOnAxis::Terms(
            self.fiche
                .terms
                .iter()
                .filter(|t| t.axis == axis && t.kind == *kind)
                .collect(),
        )
    }
}

/// What a reader knows of the format: its minor, and the minor each kind of the catalogue
/// appeared in. This crate's is [`OWN`]; the tests play a later reader with another.
#[derive(Clone, Debug)]
pub(crate) struct Catalogue {
    pub minor: u32,
    pub kinds: Vec<(Kind, u32)>,
}

/// The format 1.0: its seven kinds, all of 1.0.
pub(crate) fn own() -> Catalogue {
    Catalogue {
        minor: MINOR,
        kinds: Kind::CATALOGUE.iter().map(|k| (k.clone(), 0)).collect(),
    }
}

/// Reads a version's bytes (§ 10.4): the format, then the rules of § 2.
pub fn decode(bytes: &[u8]) -> Result<Reading, Refusal> {
    decode::decode_with(bytes, &own())
}

/// Writes a fiche in its bytes (§ 10.3), with `format` and this crate's `format_version`: the
/// terms, prescriptions and settings sorted by `id`, the recordings by `name`. The bytes are read
/// back and checked (§ 11, step 1): a fiche a reader would refuse is refused here, with the same
/// refusal.
pub fn encode(fiche: &Fiche) -> Result<Vec<u8>, Refusal> {
    encode::encode(fiche)
}

/// The example of the contract's § 12, as it writes it, for the tests of the crate's own
/// modules. The contract is `7_Docs/contrat-fiche.md`, or the file `CYCLOPS_FICHE_CONTRACT` names
/// (a mutation run plays the tests in a copy of `4_Firmware/` alone, README.md, "Tests").
#[cfg(test)]
pub(crate) fn contract_example() -> String {
    let path = std::env::var_os("CYCLOPS_FICHE_CONTRACT").map_or_else(
        || {
            std::path::PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../7_Docs/contrat-fiche.md"
            ))
        },
        std::path::PathBuf::from,
    );
    let text = std::fs::read_to_string(&path).expect("the contract");
    let section = &text[text.find("\n## 12. ").expect("its § 12")..];
    let open = section.find("```json\n").expect("its example") + "```json\n".len();
    let close = open + section[open..].find("\n```").expect("its end");
    section[open..close].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_without(kind: &str) -> serde_json::Value {
        let mut v: serde_json::Value = serde_json::from_str(&contract_example()).unwrap();
        v["terms"]
            .as_array_mut()
            .unwrap()
            .retain(|t| t["kind"] != kind);
        v
    }

    /// The format 1.0 is the first: no minor is older than this crate's. The conduct is played by
    /// a reader of a 1.1 in which the resonance would have appeared, reading a 1.0 that does not
    /// carry it.
    #[test]
    fn an_older_minor_is_read_and_a_kind_it_did_not_know_is_not_measured() {
        let reader_1_1 = Catalogue {
            minor: 1,
            kinds: Kind::CATALOGUE
                .iter()
                .map(|k| (k.clone(), u32::from(*k == Kind::Resonance)))
                .collect(),
        };
        let v = example_without("resonance");
        let bytes = serde_json::to_vec(&v).unwrap();

        let reading = decode::decode_with(&bytes, &reader_1_1).unwrap();
        assert_eq!(reading.minor, 0);
        assert_eq!(reading.kinds_after_its_format, [Kind::Resonance]);
        for axis in [Axis::Axis1, Axis::Axis2] {
            assert_eq!(
                reading.kind_on(axis, &Kind::Resonance),
                KindOnAxis::NotMeasured
            );
            assert!(matches!(
                reading.kind_on(axis, &Kind::Backlash),
                KindOnAxis::Terms(t) if t.len() == 1
            ));
        }

        // A 1.1 without it is a defect for that reader; a 1.0 without it, for this crate.
        let mut v11 = v.clone();
        v11["format_version"] = serde_json::json!("1.1");
        let r = decode::decode_with(&serde_json::to_vec(&v11).unwrap(), &reader_1_1).unwrap_err();
        assert_eq!(r.rule, Some(Rule::NoAbsentTerm));
        assert_eq!(decode(&bytes).unwrap_err().rule, Some(Rule::NoAbsentTerm));
    }

    #[test]
    fn the_reasons_have_the_contracts_names() {
        assert_eq!(Reason::Absent.as_str(), "fiche_absent");
        assert_eq!(Reason::Corrupt.as_str(), "fiche_corrupt");
        assert_eq!(Reason::Incompatible.as_str(), "fiche_incompatible");
        assert_eq!(Reason::Invalid.as_str(), "fiche_invalid");
        assert_eq!(FORMAT, "cyclops-fiche");
        assert_eq!(FORMAT_VERSION, format!("{MAJOR}.{MINOR}"));
        assert_eq!(POINTER_FORMAT, "cyclops-fiche-current");
    }
}
