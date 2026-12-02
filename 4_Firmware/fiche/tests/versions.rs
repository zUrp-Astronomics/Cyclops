//! The conduct of a reader before the version of the format (§ 10.4).

mod common;

use common::*;
use cyclops_fiche::*;
use serde_json::json;

#[test]
fn an_unknown_major_is_refused_and_the_reader_runs_without_fiche() {
    for version in ["2.0", "0.9", "11.0"] {
        let mut v = example();
        v["format_version"] = json!(version);
        let r = refusal(&v);
        assert_eq!(r.reason, Reason::Incompatible, "{r}");
        assert_eq!(r.reason.as_str(), "fiche_incompatible");
        assert_eq!(r.rule, None);
    }
    // Refused whole, before any rule: a major may change a meaning, a reader does not read « what
    // it recognises ». A version 2.0 that would be invalid in 1.0 is incompatible, not invalid.
    let mut v = example();
    v["format_version"] = json!("2.0");
    v["lineage"]["declaration"] = serde_json::Value::Null;
    remove_term(&mut v, "axis2.resonance");
    assert_eq!(refusal(&v).reason, Reason::Incompatible);

    // Another format, or none, or a version that is not one.
    for (key, value) in [
        ("format", json!("cyclops-fiche-current")),
        ("format", json!(1)),
        ("format_version", json!("1")),
        ("format_version", json!("1.x")),
        ("format_version", json!("+1.0")),
        ("format_version", json!("1.+0")),
        ("format_version", json!(" 1.0")),
        ("format_version", json!("1.0.0")),
        ("format_version", json!(".0")),
        ("format_version", json!(1.0)),
    ] {
        let mut v = example();
        v[key] = value;
        assert_eq!(refusal(&v).reason, Reason::Incompatible, "{key}");
    }
    let mut v = example();
    v.as_object_mut().unwrap().remove("format");
    assert_eq!(refusal(&v).reason, Reason::Incompatible);
    assert_eq!(decode(b"[1, 2]").unwrap_err().reason, Reason::Incompatible);
}

/// A later minor: its fields unknown, its kinds unknown, its variables unknown, its values of
/// open lists unknown. The same document at the reader's own minor is refused.
fn later(version: &str) -> serde_json::Value {
    let mut v = example();
    v["format_version"] = json!(version);
    // A field at the root, in the lineage, in a term, in a measure, in a status.
    v["thermal_model"] = json!({"state": "none"});
    v["lineage"]["site"] = json!({"latitude_rad": 0.8});
    term(&mut v, "axis1.line.worm-1")["confidence"] = json!(0.97);
    term(&mut v, "axis1.ratio")["value"]["motor_turns_per_axis_turn"]["n"] = json!(12);
    term(&mut v, "axis1.resonance")["status"]["since"] = json!("r1");
    // A term of a kind a 1.0 reader does not know, with its value; against which budget it is
    // judged, the reader does not know either.
    let terms = v["terms"].as_array_mut().unwrap();
    terms.push(json!({
        "id": "axis1.torsion", "axis": "axis1", "kind": "torsion", "domain": "scalar",
        "attachment": {"state": "attached", "stage": "s2", "face": "output"},
        "status": {"state": "reported", "why": "below_budget"},
        "value": {"torsion_rad_per_n_m": {"est": 1.0e-6, "sigma": 1.0e-7}},
        "effect": {"sky_peak_rad": 1.0e-7, "sky_rms_rad": 5.0e-8,
                   "pixels": {"state": "computed", "peak": 0.017},
                   "verdict": {"state": "judged", "budget": "pointing", "result": "within"}},
        "provenance": {"recordings": ["r1"], "protocol": "known_masses", "sources": [{"kind": "board"}]},
        "validity": {"depends_on": [{"variable": "load", "at_measure": {"state": "unknown"}}]}
    }));
    terms.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    // A variable a 1.0 reader does not know, in the worm's line.
    term(&mut v, "axis1.line.worm-1")["validity"]["depends_on"]
        .as_array_mut()
        .unwrap()
        .push(json!({"variable": "humidity", "at_measure": {"state": "known", "equals": {"percent": 60}}}));
    // Values of open lists: a need, a source, an action, a setting.
    term(&mut v, "axis2.resonance")["status"]["needs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "thermometer", "where": "tube"}));
    term(&mut v, "axis1.ratio")["provenance"]["sources"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "encoder", "floor_rad": 1.0e-6}));
    v["prescriptions"][1]["action"] = json!({"kind": "counterweight_shift", "shift_m": 0.02});
    v["settings"].as_array_mut().unwrap().push(json!({
        "id": "set-axis2-guide", "axis": "axis2", "kind": "guide_rate",
        "board_value": {"rate": 0.5}, "previous": {"rate": 1.0}, "volatile": true,
        "justification": {"terms": ["axis2.ratio"],
                          "evidence": {"kind": "measured", "measured_rad": {"est": 1.0e-5, "sigma": 1.0e-6},
                                       "resolution_rad": 1.0e-6}},
        "state": {"state": "proposed", "history": [{"state": "proposed", "at": {"kind": "this_version"}}]}
    }));
    v
}

#[test]
fn a_later_minor_is_read_its_unknown_fields_ignored() {
    let reading = decode(&bytes(&later("1.4"))).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(reading.minor, 4);
    let f = &reading.fiche;

    // The term of a kind it does not know is read as such, distinct from the known ones: its
    // value not read; it is no term of the seven kinds.
    let torsion = f.terms.iter().find(|t| t.id == "axis1.torsion").unwrap();
    assert_eq!(torsion.kind, Kind::Unknown("torsion".into()));
    assert_eq!(torsion.kind.name(), "torsion");
    assert_eq!(torsion.value, Some(TermValue::Unread));
    assert!(Kind::CATALOGUE.iter().all(|k| *k != torsion.kind));
    for kind in Kind::CATALOGUE {
        let KindOnAxis::Terms(terms) = reading.kind_on(Axis::Axis1, &kind) else {
            panic!("{}", kind.name())
        };
        assert!(terms.iter().all(|t| t.id != "axis1.torsion"));
    }

    // Its unknown fields are ignored: the known ones are the example's, value for value.
    let base = decode(example_text().as_bytes()).unwrap().fiche;
    let worm = |f: &Fiche| {
        f.terms
            .iter()
            .find(|t| t.id == "axis1.line.worm-1")
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(worm(f), worm(&base));
    assert_eq!(f.lineage, base.lineage);
    assert_eq!(f.axes, base.axes);

    // The values of open lists it does not know are shown as they are.
    let resonance = f.terms.iter().find(|t| t.id == "axis2.resonance").unwrap();
    let Status::NotMeasured { needs } = &resonance.status else {
        panic!()
    };
    assert_eq!(
        needs[1],
        Need::Unknown {
            kind: "thermometer".into()
        }
    );
    assert_eq!(
        f.prescriptions[1].action,
        Action::Unknown {
            kind: "counterweight_shift".into()
        }
    );
    let guide = f
        .settings
        .iter()
        .find(|s| s.id == "set-axis2-guide")
        .unwrap();
    assert_eq!(guide.kind, SettingKind::Unknown("guide_rate".into()));
    assert_eq!(guide.board_value, BoardValue::Unread);

    // A variable it does not know puts the term out of its domain (§ 5.5, point 4).
    let worm = f
        .terms
        .iter()
        .find(|t| t.id == "axis1.line.worm-1")
        .unwrap();
    let mut now = Configuration::new();
    now.set(
        Variable::Reversed,
        Some(Axis::Axis1),
        ConfigValue::Flag(false),
    );
    now.set(
        Variable::Load,
        None,
        ConfigValue::Text("tube-150-750+asi533+lest-350g".into()),
    );
    let base_worm = base
        .terms
        .iter()
        .find(|t| t.id == "axis1.line.worm-1")
        .unwrap();
    assert!(base_worm.judge(&now).in_domain());
    let j = worm.judge(&now);
    assert!(!j.in_domain());
    assert_eq!(
        j.departures,
        [Departure::CannotVerify {
            variable: Variable::Unknown("humidity".into()),
            axis: None
        }]
    );

    // What it did not read, it cannot write.
    assert_eq!(encode(f).unwrap_err().reason, Reason::Invalid);
}

#[test]
fn the_same_additions_at_the_readers_own_minor_are_refused() {
    let r = refusal(&later("1.0"));
    assert_eq!(r.reason, Reason::Invalid, "{r}");
    // The first met: a field the format 1.0 does not have.
    assert_eq!(r.rule, Some(Rule::Form("§ 10.4")), "{r}");
}

#[test]
fn a_later_minor_still_keeps_the_rules_of_its_major() {
    // A kind of the catalogue absent, a null, a value under not_measured: refused at 1.4 as at 1.0.
    let mut v = later("1.4");
    remove_term(&mut v, "axis1.resonance");
    assert_eq!(refusal(&v).rule, Some(Rule::NoAbsentTerm));

    let mut v = later("1.4");
    v["thermal_model"] = serde_json::Value::Null;
    assert_eq!(refusal(&v).rule, Some(Rule::NoNull));

    let mut v = later("1.4");
    term(&mut v, "axis1.resonance")["effect"] = example()["terms"][0]["effect"].clone();
    assert_eq!(refusal(&v).rule, Some(Rule::NoNumberWhenNotMeasured));
}

/// A value of a form this reader does not read — `chopper` known, in a later minor — takes its term
/// out of its domain, whatever the configuration says (§ 5.5, point 4).
#[test]
fn a_value_a_reader_does_not_read_takes_its_term_out_of_its_domain() {
    let mut v = example();
    v["format_version"] = json!("1.2");
    term(&mut v, "axis1.full_step")["validity"]["depends_on"][4]["at_measure"] =
        json!({"state": "known", "equals": {"mode": "spreadcycle", "toff": 3}});
    let f = decode(&bytes(&v)).unwrap().fiche;
    let full_step = f.terms.iter().find(|t| t.id == "axis1.full_step").unwrap();
    assert_eq!(
        full_step.validity.as_ref().unwrap().depends_on[4].at_measure,
        AtMeasure::Unread
    );
    let mut now = Configuration::new();
    now.set(
        Variable::Chopper,
        Some(Axis::Axis1),
        ConfigValue::Text("spreadcycle".into()),
    );
    let j = full_step.judge(&now);
    assert!(j.departures.contains(&Departure::CannotVerify {
        variable: Variable::Chopper,
        axis: Some(Axis::Axis1)
    }));
    assert!(
        !j.unverified
            .contains(&(Variable::Chopper, Some(Axis::Axis1)))
    );
}
