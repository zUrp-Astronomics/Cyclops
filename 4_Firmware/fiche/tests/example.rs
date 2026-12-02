//! The example of the contract (§ 12) reads without defect, and its bytes are those of § 10.3.

mod common;

use common::*;
use cyclops_fiche::*;
use std::process::Command;

#[test]
fn the_example_of_the_contract_reads_without_defect() {
    let reading = decode(example_text().as_bytes()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(reading.minor, 0);
    assert!(reading.kinds_after_its_format.is_empty());
    let f = &reading.fiche;
    assert_eq!(f.mount.id.as_str(), "eq6-validation");
    assert_eq!(
        f.terms.len(),
        20,
        "« vingt termes portent les cinq statuts »"
    );
    let mut statuses: Vec<&str> = f.terms.iter().map(|t| t.status.name()).collect();
    statuses.sort();
    statuses.dedup();
    assert_eq!(
        statuses,
        [
            "compensated",
            "not_identifiable",
            "not_measured",
            "prescribed",
            "reported"
        ]
    );
    for axis in [Axis::Axis1, Axis::Axis2] {
        for kind in Kind::CATALOGUE {
            match reading.kind_on(axis, &kind) {
                KindOnAxis::Terms(terms) => {
                    assert!(!terms.is_empty());
                    assert!(terms.iter().all(|t| t.axis == axis && t.kind == kind));
                    let all = f.terms.iter().filter(|t| t.axis == axis && t.kind == kind);
                    assert_eq!(terms.len(), all.count());
                }
                KindOnAxis::NotMeasured => panic!("1.0 knows {}", kind.name()),
            }
        }
    }
    match reading.kind_on(Axis::Axis1, &Kind::Line) {
        KindOnAxis::Terms(lines) => assert_eq!(lines.len(), 4),
        KindOnAxis::NotMeasured => panic!(),
    }
    assert_eq!(f.prescriptions.len(), 2);
    assert_eq!(f.settings.len(), 2);
}

#[test]
fn the_example_reencoded_gives_the_same_bytes() {
    let read = decode(example_text().as_bytes()).unwrap().fiche;
    let bytes = encode(&read).unwrap();
    let again = decode(&bytes).unwrap().fiche;
    assert_eq!(again, read);
    assert_eq!(encode(&again).unwrap(), bytes);
}

/// The forms of § 10.3, seen in the bytes.
#[test]
fn the_bytes_are_those_of_the_contract() {
    let f = decode(example_text().as_bytes()).unwrap().fiche;
    let text = String::from_utf8(encode(&f).unwrap()).unwrap();
    // UTF-8, no BOM, no whitespace outside the strings.
    assert!(
        text.starts_with("{\"format\":\"cyclops-fiche\",\"format_version\":\"1.0\",\"mount\":")
    );
    assert!(!text.contains('\n') && !text.contains(": ") && !text.contains(", "));
    // The keys in the order of the tables: the root (§ 1), a term (§ 5.1).
    let order = |keys: &[&str], within: &str| {
        let at: Vec<usize> = keys
            .iter()
            .map(|k| {
                within
                    .find(&format!("\"{k}\":"))
                    .unwrap_or_else(|| panic!("{k}"))
            })
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{keys:?} at {at:?}");
    };
    order(
        &[
            "format",
            "format_version",
            "mount",
            "lineage",
            "axes",
            "terms",
            "prescriptions",
            "settings",
        ],
        &text,
    );
    let worm = &text[text.find("{\"id\":\"axis1.line.worm-1\"").unwrap()..];
    let worm = &worm[..worm.find("{\"id\":\"axis1.line.worm-2\"").unwrap()];
    order(
        &[
            "id",
            "axis",
            "kind",
            "domain",
            "attachment",
            "status",
            "value",
            "effect",
            "remaining",
            "provenance",
            "validity",
        ],
        worm,
    );
    order(
        &[
            "parent",
            "algorithm",
            "recordings",
            "declaration",
            "budget",
            "imaging",
        ],
        &text,
    );
    // The lists sorted: the terms by id.
    let ids: Vec<&str> = f.terms.iter().map(|t| t.id.as_str()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);
    // The numbers: an integer as an integer, a real in its shortest form that reads back.
    for piece in [
        "\"bytes\":734003200",
        "\"equals\":720000",
        "\"exposure_s\":300}",
        "\"rms_rad\":2.424068e-6",
        "\"soft_n_m_per_rad\":{\"est\":3e4,\"sigma\":5e3}",
        "\"sky_rms_rad\":3e-5",
        "\"k\":{\"est\":50,\"sigma\":2e-3}",
        "\"value\":4}",
        "\"torque_sign\":-1",
        "\"phase_rad\":{\"est\":-1.37,\"sigma\":0.09}",
    ] {
        assert!(text.contains(piece), "{piece} not in the bytes");
    }
}

/// The order the writer is given changes nothing: the lists are sorted when written.
#[test]
fn the_same_inputs_give_the_same_bytes() {
    let f = decode(example_text().as_bytes()).unwrap().fiche;
    let bytes = encode(&f).unwrap();
    assert_eq!(encode(&f).unwrap(), bytes, "from one call to the next");

    let mut shuffled = f.clone();
    shuffled.terms.reverse();
    shuffled.prescriptions.reverse();
    shuffled.settings.reverse();
    shuffled.lineage.recordings.reverse();
    assert_eq!(
        encode(&shuffled).unwrap(),
        bytes,
        "whatever the order given"
    );

    // From one process to another: this test's own executable, run again, writes them.
    let out = temp_dir("bytes").join("example.json");
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "write_the_example_for_another_process",
            "--test-threads=1",
        ])
        .env("CYCLOPS_FICHE_BYTES", &out)
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
    assert_eq!(
        std::fs::read(&out).unwrap(),
        bytes,
        "from one process to another"
    );
}

/// Writes the example's bytes where `CYCLOPS_FICHE_BYTES` says, when it says (above).
#[test]
fn write_the_example_for_another_process() {
    if let Some(path) = std::env::var_os("CYCLOPS_FICHE_BYTES") {
        let f = decode(example_text().as_bytes()).unwrap().fiche;
        std::fs::write(path, encode(&f).unwrap()).unwrap();
    }
}

#[test]
fn the_writer_refuses_what_a_reader_would_refuse() {
    let f = decode(example_text().as_bytes()).unwrap().fiche;

    let mut nan = f.clone();
    nan.lineage.imaging = Imaging::Given {
        scale_rad_per_px: f64::NAN,
    };
    let r = encode(&nan).unwrap_err();
    assert_eq!(r.rule, Some(Rule::FiniteNumbers), "{r}");
    assert_eq!(r.at, "lineage.imaging.scale_rad_per_px");
    let mut nan = f.clone();
    nan.terms[0].effect.as_mut().unwrap().sky_rms_rad = f64::INFINITY;
    assert_eq!(
        encode(&nan).unwrap_err().at,
        "terms[axis1.backlash].sky_rms_rad"
    );

    let mut absent = f.clone();
    absent.terms.retain(|t| t.id != "axis2.resonance");
    let r = encode(&absent).unwrap_err();
    assert_eq!(r.rule, Some(Rule::NoAbsentTerm), "{r}");

    let mut valued = f.clone();
    let resonance = valued
        .terms
        .iter_mut()
        .find(|t| t.id == "axis1.resonance")
        .unwrap();
    resonance.value = Some(TermValue::Resonance(ResonanceValue {
        frequency_hz: Mesure {
            est: 0.0,
            sigma: 1.0,
        },
        damping_ratio: Mesure {
            est: 0.0,
            sigma: 1.0,
        },
    }));
    let r = encode(&valued).unwrap_err();
    assert_eq!(r.rule, Some(Rule::NoNumberWhenNotMeasured), "{r}");

    let mut unread = f.clone();
    unread.terms[0].value = Some(TermValue::Unread);
    assert_eq!(encode(&unread).unwrap_err().reason, Reason::Invalid);
}

/// The forms the example does not show — no parent, no declaration, no budget, no scale, an
/// unknown chain, a ratio identified, terms unattached, an electrical phase, a range, the other
/// sources, needs and costs, settings refused, an alt-az mount — read, and write back the same.
#[test]
fn every_other_form_reads_and_writes_back() {
    use serde_json::json;
    let mut v = example();
    v["mount"] = json!({"id": "dobson-1", "family": "altaz", "variant": "dobson"});
    v["axes"]["axis1"]["role"] = json!("az");
    v["axes"]["axis2"] = json!({"role": "alt", "chain": {"origin": "unknown"}});
    v["axes"]["axis1"]["chain"]["stages"][1]["ratio"] =
        json!({"state": "identified", "measure": {"est": 180.02, "sigma": 0.01}});
    let l = &mut v["lineage"];
    l["parent"] = json!({"state": "none"});
    l["declaration"] = json!({"state": "none"});
    l["budget"] = json!({"holding": {"state": "none"}, "pointing": {"state": "none"}});
    l["imaging"] = json!({"state": "none"});
    for t in v["terms"].as_array_mut().unwrap() {
        for key in ["effect", "remaining"] {
            if t[key].get("pixels").is_some() {
                t[key]["pixels"] = json!({"state": "no_scale"});
                t[key]["verdict"] = json!({"state": "no_budget"});
            }
        }
        if t["axis"] == "axis2"
            && t["attachment"]["stage"] != "motor"
            && t.get("attachment").is_some()
        {
            t["attachment"] = json!({"state": "unattached"});
        }
    }
    term(&mut v, "axis1.geometric_residual")["value"]["pier_side"] = json!("none");
    term(&mut v, "axis1.line.worm-2")["value"]["phase_origin"] = json!({"state": "electrical"});
    term(&mut v, "axis1.line.worm-1")["value"]["nonrepeatable_rad"] =
        json!({"est": 1.0e-6, "sigma": 1.0e-7});
    term(&mut v, "axis1.stiffness")["validity"]["depends_on"][1]["at_measure"] =
        json!({"state": "known", "range": [280, 290.5]});
    term(&mut v, "axis1.ratio")["provenance"]["sources"] = json!([
        {"kind": "board"}, {"kind": "angle_sensor", "floor_rad": 1.0e-6},
        {"kind": "accelerometer", "floor_m_per_s2": 1.0e-3}, {"kind": "gyro", "floor_rad_per_s": 1.0e-5}
    ]);
    term(&mut v, "axis1.resonance")["status"]["needs"] = json!([
        {"kind": "sensor", "sensor": "gyro"}, {"kind": "sky"}, {"kind": "coverage", "pier_side": "east"},
        {"kind": "sensor", "sensor": "angle_sensor"}
    ]);
    term(&mut v, "axis2.geometric_residual")["status"]["confounded_with"] = json!([
        {"kind": "effect", "effect": "refraction"}, {"kind": "effect", "effect": "stick_slip"},
        {"kind": "term", "term": "axis1.geometric_residual"}
    ]);
    v["prescriptions"][0]["cost"] = json!({
        "torque": {"state": "not_computed"},
        "goto_margin": {"state": "measured", "fraction": 0.1},
        "wear": {"state": "assessed", "level": "moderate"}
    });
    v["prescriptions"][1]
        .as_object_mut()
        .unwrap()
        .remove("axis");
    v["prescriptions"][1]["action"] = json!({"kind": "belt_tension", "tension_n": 40});
    v["prescriptions"][1]["state"] = json!({"state": "proposed", "history": [
        {"state": "declined", "at": {"kind": "recording", "recording": "r1"}},
        {"state": "proposed", "at": {"kind": "this_version"}}
    ]});
    let refused = |id: &str,
                   kind: &str,
                   value: serde_json::Value,
                   previous: serde_json::Value,
                   restored| {
        json!({
            "id": id, "axis": "axis1", "kind": kind, "board_value": value, "previous": previous,
            "volatile": true,
            "justification": {"terms": ["axis1.ratio"],
                              "evidence": {"kind": "measured", "measured_rad": {"est": 1.0e-5, "sigma": 1.0e-6},
                                           "resolution_rad": 1.0e-6}},
            "state": {"state": "refused", "history": [
                {"state": "tried", "at": {"kind": "recording", "recording": "r2"}},
                {"state": "refused", "at": {"kind": "this_version"}}
            ], "previous_restored": restored}
        })
    };
    let settings = v["settings"].as_array_mut().unwrap();
    settings.push(refused(
        "set-axis1-microsteps",
        "microsteps",
        json!(16),
        json!(8),
        json!({"state": "read_back", "at": {"kind": "recording", "recording": "r2"}}),
    ));
    settings.push(refused(
        "set-axis1-phase",
        "phase_table",
        json!("a".repeat(64)),
        json!("none"),
        json!({"state": "not_read_back"}),
    ));
    settings.push(refused(
        "set-axis1-reduction",
        "reduction",
        json!(720_100),
        json!(720_000),
        json!({"state": "not_read_back"}),
    ));
    settings.push(refused(
        "set-axis1-reversed",
        "reversed",
        json!(true),
        json!(false),
        json!({"state": "not_read_back"}),
    ));
    settings.push(refused(
        "set-axis1-steps",
        "steps_per_turn",
        json!(400),
        json!(200),
        json!({"state": "not_read_back"}),
    ));
    settings.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));

    let read = decode(&bytes(&v)).unwrap_or_else(|r| panic!("{r}")).fiche;
    assert_eq!(read.mount.variant, Some(Variant::Dobson));
    assert_eq!(read.axes.axis2.chain.stages, None);
    assert_eq!(read.lineage.parent, Parent::None);
    let written = encode(&read).unwrap();
    let again = decode(&written).unwrap().fiche;
    assert_eq!(again, read);
    assert_eq!(encode(&again).unwrap(), written);
}
