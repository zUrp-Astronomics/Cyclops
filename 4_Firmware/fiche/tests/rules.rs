//! The rules of § 2: each has a faulty variant of the example, refused whole with the motive
//! `fiche_invalid` and an error that names the rule (§ 10.4, point 4).

mod common;

use common::*;
use cyclops_fiche::{Rule, decode};
use serde_json::{Value, json};

// ------------------------------------------------------------------------------- § 2, rule 1

#[test]
fn a_not_measured_term_that_carries_a_value_is_refused() {
    let mut v = example();
    term(&mut v, "axis1.resonance")["value"] = json!({
        "frequency_hz": {"est": 0, "sigma": 1},
        "damping_ratio": {"est": 0, "sigma": 1}
    });
    let r = refused_for(&v, Rule::NoNumberWhenNotMeasured);
    assert!(r.to_string().contains("§ 2, rule 1"), "{r}");
    assert!(r.at.ends_with(".value"), "{r}");

    // Nor an effect, a remaining or a validity, under not_measured or not_identifiable.
    let effect = example()["terms"][0]["effect"].clone();
    let validity = example()["terms"][0]["validity"].clone();
    for (id, key, value) in [
        ("axis1.resonance", "effect", effect.clone()),
        (
            "axis2.line.worm-1",
            "remaining",
            json!({"state": "not_measured"}),
        ),
        ("axis2.full_step", "validity", validity.clone()),
        ("axis2.geometric_residual", "effect", effect),
        ("axis2.geometric_residual", "validity", validity),
    ] {
        let mut v = example();
        term(&mut v, id)[key] = value;
        let r = refused_for(&v, Rule::NoNumberWhenNotMeasured);
        assert!(r.at.ends_with(key), "{id}.{key}: {r}");
    }
}

#[test]
fn a_null_is_refused_wherever_it_is() {
    for path in [
        "/lineage/declaration",
        "/terms/0/effect/sky_peak_rad",
        "/settings/0/previous",
        "/mount/id",
    ] {
        let mut v = example();
        *v.pointer_mut(path).unwrap() = Value::Null;
        let r = refused_for(&v, Rule::NoNull);
        assert!(r.to_string().contains("null"), "{r}");
    }
    // In a field no reader knows, all the same.
    let mut v = example();
    v["axes"]["axis1"]["torsion"] = Value::Null;
    refused_for(&v, Rule::NoNull);
}

#[test]
fn an_axis_without_a_kind_is_refused() {
    for id in [
        "axis2.resonance",
        "axis1.ratio",
        "axis2.geometric_residual",
        "axis1.stiffness",
        "axis2.backlash",
        "axis1.full_step",
    ] {
        let mut v = example();
        remove_term(&mut v, id);
        let r = refused_for(&v, Rule::NoAbsentTerm);
        assert!(r.detail.contains("absence is not a value"), "{r}");
    }
    // Every line the chain expects: the input shaft of each stage.
    for id in ["axis2.line.worm-1", "axis1.line.pulley-1"] {
        let mut v = example();
        remove_term(&mut v, id);
        refused_for(&v, Rule::NoAbsentTerm);
    }
    // A line no stage expects may go: the worm's second harmonic.
    let mut v = example();
    remove_term(&mut v, "axis2.line.worm-2");
    decode(&bytes(&v)).unwrap();
    // A harmonic drive expects the line of its wave.
    let mut v = example();
    v["axes"]["axis2"]["chain"]["stages"][1]["type"] = json!("harmonic");
    let r = refused_for(&v, Rule::NoAbsentTerm);
    assert!(r.detail.contains("wave"), "{r}");
}

#[test]
fn a_required_field_absent_is_not_given_a_default() {
    for (path, key) in [
        ("/terms/0", "remaining"),
        ("/terms/7", "provenance"),
        ("/terms/7", "validity"),
        ("/terms/7", "effect"),
        ("/terms/0", "attachment"),
        ("/lineage", "imaging"),
        ("/lineage/budget/holding", "exposure_s"),
        ("/settings/0", "previous"),
        ("/prescriptions/0", "cost"),
        ("/terms/12", "provenance"),
        ("/terms/0/validity/depends_on/0/at_measure", "equals"),
        ("/settings/1/justification/evidence", "measured_rad"),
        ("/settings/1/justification/evidence", "resolution_rad"),
    ] {
        let mut v = example();
        v.pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key)
            .unwrap();
        let r = refused_for(&v, Rule::NoDefault);
        assert!(
            r.at.ends_with(key) || r.at.ends_with('…') || r.at.ends_with("at_measure"),
            "{path}/{key}: {r}"
        );
    }
}

// ------------------------------------------------------------------------------- § 2, rule 2

#[test]
fn a_measure_without_its_uncertainty_is_refused() {
    let mut v = example();
    term(&mut v, "axis1.ratio")["value"]["motor_turns_per_axis_turn"]["sigma"] = json!(0);
    let r = refused_for(&v, Rule::MeasureHasUncertainty);
    assert!(r.to_string().contains("§ 2, rule 2"), "{r}");

    let mut v = example();
    term(&mut v, "axis1.line.worm-1")["value"]["k"]["sigma"] = json!(-2e-5);
    refused_for(&v, Rule::MeasureHasUncertainty);

    let mut v = example();
    term(&mut v, "axis1.line.worm-1")["value"]["k"] = json!(0.25);
    refused_for(&v, Rule::MeasureHasUncertainty);

    let mut v = example();
    term(&mut v, "axis1.geometric_residual")["value"]["residual_rad"][2][1]
        .as_object_mut()
        .unwrap()
        .remove("sigma");
    refused_for(&v, Rule::MeasureHasUncertainty);

    let mut v = example();
    v["settings"][1]["justification"]["evidence"]["measured_rad"]["sigma"] = json!(0.0);
    refused_for(&v, Rule::MeasureHasUncertainty);
}

// ------------------------------------------------------------------------------- § 2, rule 3

#[test]
fn a_number_that_is_not_finite_is_refused() {
    // JSON has no NaN nor infinity; a number out of range is the one way to write one.
    let text = example_text().replacen(
        "\"sky_peak_rad\": 1.066590e-4",
        "\"sky_peak_rad\": 1e999",
        1,
    );
    assert_ne!(text, example_text());
    let r = decode(text.as_bytes()).unwrap_err();
    assert_eq!(r.rule, Some(Rule::FiniteNumbers), "{r}");
    assert!(r.to_string().contains("§ 2, rule 3"), "{r}");

    let text = example_text().replacen("\"exposure_s\": 300", "\"exposure_s\": -1E+400", 1);
    assert_eq!(
        decode(text.as_bytes()).unwrap_err().rule,
        Some(Rule::FiniteNumbers)
    );
}

// ------------------------------------------------------------------------------- § 2, rule 4

#[test]
fn an_identifier_twice_or_without_its_axis_is_refused() {
    let mut v = example();
    term(&mut v, "axis1.ratio")["id"] = json!("axis2.ratio-of-axis1");
    let r = refused_for(&v, Rule::Identifiers);
    assert!(r.detail.contains("axis1."), "{r}");

    let mut v = example();
    let copy = term(&mut v, "axis1.resonance").clone();
    v["terms"].as_array_mut().unwrap().insert(9, copy);
    refused_for(&v, Rule::Identifiers);

    let mut v = example();
    v["prescriptions"][1]["id"] = json!("p-axis1-imbalance");
    refused_for(&v, Rule::Identifiers);

    let mut v = example();
    v["settings"][0]["id"] = json!("set-axis2-backlash");
    refused_for(&v, Rule::Identifiers);
}

// ------------------------------------------------------------------------------- § 2, rule 5

#[test]
fn a_reference_that_does_not_resolve_is_refused() {
    let cases: [(&str, Value); 9] = [
        ("/terms/7/provenance/recordings/0", json!("r3")),
        ("/terms/0/attachment/stage", json!("s3")),
        ("/terms/10/status/setting", json!("set-axis2-chopper")),
        ("/terms/0/status/prescription", json!("p-axis1-belt")),
        (
            "/prescriptions/0/justification/terms/0",
            json!("axis1.torsion"),
        ),
        (
            "/settings/0/justification/terms/0",
            json!("axis2.full_steps"),
        ),
        ("/terms/5/value/phase_origin/recording", json!("r9")),
        ("/settings/1/state/history/1/at/recording", json!("r0")),
        (
            "/terms/12/status/confounded_with",
            json!([{"kind": "term", "term": "axis2.flexure"}]),
        ),
    ];
    for (path, value) in cases {
        let mut v = example();
        *v.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = value;
        let r = refused_for(&v, Rule::ReferencesResolve);
        assert!(r.to_string().contains("§ 2, rule 5"), "{path}: {r}");
    }
}

// ------------------------------------------------------------------------------- § 2, rule 6

#[test]
fn a_value_out_of_its_list_is_refused() {
    // Closed lists, at any minor.
    for (path, value) in [
        ("/terms/0/status/state", json!("estimated")),
        ("/terms/0/domain", json!("time")),
        ("/mount/family", json!("fork")),
        ("/terms/1/status/why", json!("too_small")),
        ("/settings/1/state/state", json!("installed")),
        (
            "/terms/0/validity/depends_on/0/at_measure/state",
            json!("assumed"),
        ),
    ] {
        let mut v = example();
        *v.pointer_mut(path).unwrap() = value.clone();
        refused_for(&v, Rule::Lists);
        v["format_version"] = json!("1.3");
        refused_for(&v, Rule::Lists);
    }
    // Open lists, at the reader's own minor: a value it does not know is a defect of the writer.
    for (path, value) in [
        ("/terms/9/kind", json!("torsion")),
        ("/terms/8/status/needs/0/kind", json!("thermometer")),
        ("/terms/0/value/signature", json!("stick")),
        ("/axes/axis1/chain/stages/0/type", json!("chain")),
        ("/terms/0/validity/depends_on/1/variable", json!("humidity")),
        ("/prescriptions/1/action/kind", json!("counterweight")),
        ("/terms/0/provenance/sources/1/kind", json!("encoder")),
    ] {
        let mut v = example();
        *v.pointer_mut(path).unwrap() = value;
        let r = refused_for(&v, Rule::Lists);
        assert!(r.to_string().contains("§ 2, rule 6"), "{path}: {r}");
    }
}

// --------------------------------------------------- the forms that bind one object to another

#[test]
fn the_forms_of_the_tables_hold() {
    let cases: [(&str, Value, &str); 15] = [
        // § 5.2: a term compensated by the board cites a setting validated.
        ("/settings/1/state/state", json!("tried"), "§ 5.2"),
        // § 5.2: prescribed cites a prescription proposed.
        ("/prescriptions/1/state/state", json!("applied"), "§ 5.2"),
        // § 5.2: the entry criterion.
        ("/terms/5/effect/verdict/result", json!("within"), "§ 5.2"),
        // § 5.3: the residual is judged against the pointing.
        ("/terms/2/effect/verdict/budget", json!("holding"), "§ 5.3"),
        ("/terms/0/effect/sky_rms_rad", json!(2e-4), "§ 5.3"),
        // § 5.5: the axis of a variable per axis.
        (
            "/terms/0/validity/depends_on/1/axis",
            json!("axis1"),
            "§ 5.5",
        ),
        // § 5.5: a range for a number only.
        (
            "/terms/0/validity/depends_on/2/at_measure",
            json!({"state": "known", "range": [0, 1]}),
            "§ 5.5",
        ),
        // § 5.5: the form fixed by the variable.
        (
            "/terms/0/validity/depends_on/2/at_measure/equals",
            json!("false"),
            "§ 5.5",
        ),
        // § 6: the domain fixed by the kind.
        ("/terms/0/domain", json!("motor_angle"), "§ 6"),
        // § 6.2: a phase in (−π, π].
        ("/terms/5/value/phase_rad/est", json!(3.5), "§ 6.2"),
        // § 6.7: the nodes strictly increasing.
        (
            "/terms/2/value/axis1_nodes_rad",
            json!([-1.0, 1.0, 0.0]),
            "§ 6.7",
        ),
        // § 4: a role of the family.
        ("/axes/axis1/role", json!("az"), "§ 4"),
        // § 3: the recordings sorted by name, their ids r1, r2… in that order.
        ("/lineage/recordings/0/id", json!("r2"), "§ 3"),
        // § 10.3: the terms sorted by id.
        ("/terms/0/id", json!("axis1.zz"), "§ 10.3"),
        // § 10.4: a field the format 1.0 does not have.
        ("/terms/0/torsion", json!(1), "§ 10.4"),
    ];
    for (path, value, section) in cases {
        let mut v = example();
        match v.pointer_mut(path) {
            Some(slot) => *slot = value,
            None => {
                let (parent, key) = path.rsplit_once('/').unwrap();
                v.pointer_mut(parent).unwrap()[key] = value;
            }
        }
        let r = refusal(&v);
        assert_eq!(r.rule, Some(Rule::Form(section)), "{path}: {r}");
    }
    // The form of chopper is not fixed in 1.0 (§ 14): known at the measure, it is refused.
    let mut v = example();
    term(&mut v, "axis1.full_step")["validity"]["depends_on"][4]["at_measure"] =
        json!({"state": "known", "equals": "spreadcycle"});
    assert_eq!(refusal(&v).rule, Some(Rule::Form("§ 5.5")));
}

#[test]
fn a_document_that_is_not_json_is_corrupt() {
    for text in [
        String::new(),
        example_text()[..100].to_owned(),
        example_text().replacen("\"format\"", "\"format\": 1, \"format\"", 1),
        format!("\u{feff}{}", example_text()),
    ] {
        let r = decode(text.as_bytes()).unwrap_err();
        assert_eq!(r.reason.as_str(), "fiche_corrupt", "{r}");
    }
}

/// Every discriminant and every value of a list, one at a time, out of its list: refused at the
/// reader's own minor (rule 6); at a later minor, still refused if the list is closed, read if it
/// is open.
#[test]
fn every_value_of_a_list_out_of_it_is_refused_where_its_list_is_closed() {
    const LISTED: [&str; 20] = [
        "state",
        "kind",
        "by",
        "why",
        "domain",
        "role",
        "origin",
        "family",
        "budget",
        "result",
        "sensor",
        "level",
        "pier_side",
        "type",
        "part",
        "signature",
        "variable",
        "effect",
        "variant",
        "axis",
    ];
    fn open(path: &str, key: &str) -> bool {
        match key {
            "type" | "part" | "signature" | "variable" | "effect" | "variant" => true,
            "kind" => {
                let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
                let depth = parent.matches('/').count();
                (parent.starts_with("/terms/") && depth == 2)
                    || parent.contains("/needs/")
                    || parent.contains("/sources/")
                    || parent.ends_with("/action")
                    || (parent.starts_with("/settings/") && depth == 2)
            }
            _ => false,
        }
    }
    fn walk(v: &Value, path: String, out: &mut Vec<(String, String)>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    let p = format!("{path}/{k}");
                    if x.is_string() && LISTED.contains(&k.as_str()) {
                        out.push((p.clone(), k.clone()));
                    }
                    walk(x, p, out);
                }
            }
            Value::Array(items) => {
                for (i, x) in items.iter().enumerate() {
                    walk(x, format!("{path}/{i}"), out);
                }
            }
            _ => {}
        }
    }
    let mut places = Vec::new();
    walk(&example(), String::new(), &mut places);
    assert!(places.len() > 300, "{} places", places.len());
    let (mut closed, mut opened) = (0, 0);
    for (path, key) in places {
        let mut v = example();
        *v.pointer_mut(&path).unwrap() = json!("bogus");
        let r = refusal(&v);
        assert_eq!(r.rule, Some(Rule::Lists), "{path}: {r}");
        v["format_version"] = json!("1.4");
        let later = decode(&bytes(&v));
        if open(&path, &key) {
            opened += 1;
            assert!(
                later
                    .as_ref()
                    .map_or_else(|r| r.rule != Some(Rule::Lists), |_| true),
                "{path}: an open list at a later minor"
            );
        } else {
            closed += 1;
            assert_eq!(
                later.unwrap_err().rule,
                Some(Rule::Lists),
                "{path}: a closed list"
            );
        }
    }
    assert!(
        closed > 200 && opened > 50,
        "{closed} closed, {opened} open"
    );
}

#[test]
fn a_refusal_says_its_reason_its_rule_and_where() {
    let mut v = example();
    term(&mut v, "axis1.resonance")["value"] = json!({});
    let r = refusal(&v);
    assert_eq!(
        r.to_string(),
        "fiche_invalid: § 2, rule 1 (not measured is never zero: no number): at terms[8].value: \
         a term not_measured has no value: not measured is never zero"
    );
    let mut v = example();
    v["format"] = json!("cyclops-fiche-current");
    let r = refusal(&v);
    assert_eq!(
        r.to_string(),
        "fiche_incompatible: format \"cyclops-fiche-current\", not \"cyclops-fiche\""
    );
    let mut v = example();
    term(&mut v, "axis1.ratio")["kind"] = json!("ratios");
    assert!(refusal(&v).to_string().contains("§ 2, rule 6"));
}

/// More forms, one variant each, and the edges that are not defects.
#[test]
fn the_forms_hold_at_their_edges() {
    let refused: [(&str, Value, &str); 22] = [
        (
            "/lineage/recordings/1/name",
            json!("session-00000042-000001.cyrec"),
            "§ 10.3",
        ),
        (
            "/lineage/recordings/0/utc/last",
            json!("2026-11-01T00:00:00Z"),
            "§ 3",
        ),
        (
            "/lineage/recordings/0/utc/first",
            json!("2026-11-02 19:41:07"),
            "§ 3",
        ),
        (
            "/lineage/recordings/0/utc/first",
            json!("2026-13-02T19:41:07Z"),
            "§ 3",
        ),
        ("/lineage/budget/holding/rms_rad", json!(0), "§ 3"),
        ("/lineage/budget/holding/exposure_s", json!(-300), "§ 3"),
        ("/lineage/budget/pointing/peak_rad", json!(0), "§ 3"),
        ("/lineage/imaging/scale_rad_per_px", json!(0), "§ 3"),
        ("/axes/axis1/chain/stages/1/ratio/value", json!(0), "§ 4"),
        ("/axes/axis1/chain/stages/0/teeth/input", json!(0), "§ 4"),
        ("/axes/axis1/chain/stages/0/teeth/output", json!(0), "§ 4"),
        ("/axes/axis1/chain/stages", json!([]), "§ 4"),
        ("/axes/axis1/chain/stages/1/id", json!("s3"), "§ 4"),
        (
            "/terms/7/attachment",
            json!({"state": "attached", "stage": "s1"}),
            "§ 6",
        ),
        ("/terms/4/attachment/harmonic", json!(0), "§ 6.2"),
        (
            "/terms/8/status/needs/0",
            json!({"kind": "coverage", "pier_side": "none"}),
            "§ 5.2",
        ),
        (
            "/terms/8/provenance",
            json!({"recordings": ["r1"], "protocol": "x", "sources": [{"kind": "board"}]}),
            "§ 5.1",
        ),
        (
            "/terms/7/remaining",
            json!({"state": "not_measured"}),
            "§ 5.1",
        ),
        (
            "/terms/5/value/phase_rad/est",
            json!(-std::f64::consts::PI),
            "§ 6.2",
        ),
        (
            "/terms/2/value/residual_rad/0",
            json!([{"est": 1.0e-5, "sigma": 1.0e-6}]),
            "§ 6.7",
        ),
        ("/terms/0/effect/pixels/peak", json!(-1.0), "§ 5.3"),
        (
            "/terms/0/effect/pixels",
            json!({"state": "no_scale"}),
            "§ 5.3",
        ),
    ];
    for (path, value, section) in refused {
        let mut v = example();
        set(&mut v, path, value);
        let r = refusal(&v);
        assert_eq!(r.rule, Some(Rule::Form(section)), "{path}: {r}");
    }
    let refused_too: [(&str, Value, &str); 6] = [
        (
            "/terms/0/effect/verdict",
            json!({"state": "no_budget"}),
            "§ 5.3",
        ),
        ("/terms/2/value/residual_rad", json!([]), "§ 6.7"),
        (
            "/terms/1/validity/depends_on/5/at_measure/equals",
            json!("a table"),
            "§ 5.5",
        ),
        ("/settings/1/board_value", json!(38), "§ 5.5"),
        (
            "/terms/0/validity/depends_on/0/axis",
            json!("axis2"),
            "§ 5.5",
        ),
        (
            "/terms/1/validity/depends_on/4",
            json!({"variable": "load", "at_measure": {"state": "unknown"}}),
            "§ 5.5",
        ),
    ];
    for (path, value, section) in refused_too {
        let mut v = example();
        set(&mut v, path, value);
        let r = refusal(&v);
        assert_eq!(r.rule, Some(Rule::Form(section)), "{path}: {r}");
    }
    let more: [(&str, Value, &str); 8] = [
        ("/terms/3/effect/verdict/result", json!("above"), "§ 5.2"),
        (
            "/terms/0/validity/depends_on/3",
            json!({"variable": "load", "at_measure": {"state": "unknown"}}),
            "§ 5.5",
        ),
        (
            "/terms/1/validity/depends_on/7/at_measure",
            json!({"state": "known", "range": [290, 280]}),
            "§ 5.5",
        ),
        ("/prescriptions/0/action/torque_sign", json!(2), "§ 7"),
        ("/settings/1/kind", json!("chopper"), "§ 8"),
        (
            "/settings/1/justification/evidence/measured_",
            json!({"est": 1.0, "sigma": 0.1}),
            "§ 8",
        ),
        (
            "/settings/1/justification/evidence/resolution_rad",
            json!(0),
            "§ 8",
        ),
        (
            "/settings/1/state/previous_restored",
            json!({"state": "not_read_back"}),
            "§ 8",
        ),
    ];
    for (path, value, section) in more {
        let mut v = example();
        set(&mut v, path, value);
        if path.ends_with("measured_") {
            let e = v.pointer_mut("/settings/1/justification/evidence").unwrap();
            e.as_object_mut().unwrap().remove("measured_rad");
        }
        let r = refusal(&v);
        assert_eq!(r.rule, Some(Rule::Form(section)), "{path}: {r}");
    }
    let mut v = example();
    set(&mut v, "/terms/0/effect/pixels/peak", json!(-1.0));
    assert!(refusal(&v).detail.contains("≥ 0"));
    let mut v = example();
    let e = v
        .pointer_mut("/settings/1/justification/evidence")
        .unwrap()
        .as_object_mut()
        .unwrap();
    let m = e.remove("measured_rad").unwrap();
    e.insert("measured_Rad".into(), m);
    assert_eq!(refusal(&v).rule, Some(Rule::Form("§ 8")));
    // A refused setting says whether its previous value was read back, in its closed list.
    let mut v = example();
    v["settings"][1]["state"] = json!({"state": "refused", "history": [
        {"state": "refused", "at": {"kind": "this_version"}}],
        "previous_restored": {"state": "lost"}});
    assert_eq!(refusal(&v).rule, Some(Rule::Lists));
    // A range of one value holds.
    let mut v = example();
    set(
        &mut v,
        "/terms/1/validity/depends_on/7/at_measure",
        json!({"state": "known", "range": [280, 280]}),
    );
    decode(&bytes(&v)).unwrap();

    // A phase table set to a value that is not one.
    let mut v = example();
    v["settings"][0]["kind"] = json!("phase_table");
    v["settings"][0]["board_value"] = json!("a table");
    v["settings"][0]["previous"] = json!("none");
    v["settings"][0]["justification"]["evidence"]["candidates"] = json!([
        {"board_value": "none", "sky_rms_rad": {"est": 1.0e-6, "sigma": 1.0e-7}}
    ]);
    assert_eq!(refusal(&v).rule, Some(Rule::Form("§ 8")));
    v["settings"][0]["board_value"] = json!("b".repeat(64));
    decode(&bytes(&v)).unwrap();

    // The edges that hold: π itself, one instant for first and last, a phase table's sum.
    let accepted: [(&str, Value); 4] = [
        ("/terms/5/value/phase_rad/est", json!(std::f64::consts::PI)),
        (
            "/lineage/recordings/0/utc/last",
            json!("2026-11-02T19:41:07Z"),
        ),
        (
            "/lineage/recordings/0/utc/first",
            json!("2026-11-02T19:41:07.250Z"),
        ),
        (
            "/terms/1/validity/depends_on/5/at_measure/equals",
            json!("c".repeat(64)),
        ),
    ];
    for (path, value) in accepted {
        let mut v = example();
        *v.pointer_mut(path).unwrap() = value;
        decode(&bytes(&v)).unwrap_or_else(|r| panic!("{path}: {r}"));
    }
}
