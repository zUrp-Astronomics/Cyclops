//! What a reader judges (§ 5.5) and the phase it may apply (§ 6.2), on the contract's example.

mod common;

use common::*;
use cyclops_fiche::*;

fn fiche() -> Fiche {
    decode(example_text().as_bytes()).unwrap().fiche
}

/// The configuration the example was measured in, as the sources would publish it now: the
/// liaison for the board's values (the current at the end of the recordings, 1 200 mA), the
/// declaration for the rest; no temperature (no source).
fn as_measured() -> Configuration {
    use Axis::*;
    use ConfigValue::*;
    let mut c = Configuration::new();
    for axis in [Axis1, Axis2] {
        c.set(Variable::Reversed, Some(axis), Flag(false));
        c.set(Variable::Reduction, Some(axis), Integer(720_000));
        c.set(Variable::StepsPerTurn, Some(axis), Integer(200));
        c.set(Variable::Microsteps, Some(axis), Integer(8));
        c.set(Variable::Silent, Some(axis), Flag(false));
        c.set(Variable::PhaseTable, Some(axis), Text("none".into()));
    }
    c.set(
        Variable::Current,
        Some(Axis1),
        ConfigValue::Current(cyclops_fiche::Current {
            low_ma: 600,
            high_ma: 1200,
        }),
    );
    c.set(
        Variable::BacklashSetting,
        Some(Axis1),
        Backlash(BacklashSetting {
            arcsec: 0,
            rate: 32,
        }),
    );
    c.set(
        Variable::BacklashSetting,
        Some(Axis2),
        Backlash(BacklashSetting {
            arcsec: 38,
            rate: 32,
        }),
    );
    c.set(
        Variable::Driver,
        None,
        ConfigValue::Driver(cyclops_fiche::Driver {
            axis_driver: 4,
            board: 260,
        }),
    );
    c.set(Variable::Optics, None, Text("tube-150-750".into()));
    c.set(Variable::Camera, None, Text("asi533".into()));
    c.set(Variable::Finder, None, Text("imx296-16mm".into()));
    c.set(
        Variable::Load,
        None,
        Text("tube-150-750+asi533+lest-350g".into()),
    );
    c
}

fn out_of_domain(f: &Fiche, now: &Configuration) -> Vec<String> {
    f.terms
        .iter()
        .filter(|t| !t.judge(now).in_domain())
        .map(|t| t.id.clone())
        .collect()
}

#[test]
fn in_its_configuration_every_term_is_in_its_domain() {
    let f = fiche();
    let now = as_measured();
    assert_eq!(out_of_domain(&f, &now), Vec::<String>::new());
    // A dependency unknown at the measure is not verified, not a departure (point 3): the
    // temperature, the chopper.
    let full_step = f.terms.iter().find(|t| t.id == "axis1.full_step").unwrap();
    let j = full_step.judge(&now);
    assert!(j.in_domain());
    assert_eq!(
        j.unverified,
        [
            (Variable::Chopper, Some(Axis::Axis1)),
            (Variable::Temperature, None)
        ]
    );
}

#[test]
fn a_change_of_current_takes_out_only_the_terms_that_depend_on_it() {
    let f = fiche();
    let mut now = as_measured();
    // The other current measured: still in its domain (one_of).
    now.set(
        Variable::Current,
        Some(Axis::Axis1),
        ConfigValue::Current(Current {
            low_ma: 600,
            high_ma: 1500,
        }),
    );
    assert_eq!(out_of_domain(&f, &now), Vec::<String>::new());
    // A current never measured: only the full-step error of axis 1 leaves its domain.
    let changed = ConfigValue::Current(Current {
        low_ma: 600,
        high_ma: 1800,
    });
    now.set(Variable::Current, Some(Axis::Axis1), changed.clone());
    assert_eq!(out_of_domain(&f, &now), ["axis1.full_step"]);
    let full_step = f.terms.iter().find(|t| t.id == "axis1.full_step").unwrap();
    assert_eq!(
        full_step.judge(&now).departures,
        [Departure::Changed {
            variable: Variable::Current,
            axis: Some(Axis::Axis1),
            current: changed
        }]
    );
    // The current of the other axis is another variable.
    let mut now = as_measured();
    now.set(
        Variable::Current,
        Some(Axis::Axis2),
        ConfigValue::Current(Current {
            low_ma: 100,
            high_ma: 200,
        }),
    );
    assert_eq!(out_of_domain(&f, &now), Vec::<String>::new());
}

#[test]
fn a_change_of_camera_leaves_the_worm_line_in_its_domain() {
    let f = fiche();
    let mut now = as_measured();
    now.set(Variable::Camera, None, ConfigValue::Text("asi2600".into()));
    let out = out_of_domain(&f, &now);
    assert_eq!(out, ["axis1.geometric_residual"]);
    let worm = f
        .terms
        .iter()
        .find(|t| t.id == "axis1.line.worm-1")
        .unwrap();
    assert!(worm.judge(&now).in_domain());
}

#[test]
fn a_current_value_unknown_is_not_supposed_unchanged() {
    let f = fiche();
    let mut now = Configuration::new();
    now.set(
        Variable::Load,
        None,
        ConfigValue::Text("tube-150-750+asi533+lest-350g".into()),
    );
    // No `reversed` published yet: every line is out (point 2).
    let worm = f
        .terms
        .iter()
        .find(|t| t.id == "axis1.line.worm-1")
        .unwrap();
    assert_eq!(
        worm.judge(&now).departures,
        [Departure::CurrentUnknown {
            variable: Variable::Reversed,
            axis: Some(Axis::Axis1)
        }]
    );
    // A term not measured has nothing to judge.
    let resonance = f.terms.iter().find(|t| t.id == "axis1.resonance").unwrap();
    assert_eq!(resonance.judge(&Configuration::new()), Judgement::default());
}

#[test]
fn a_range_holds_its_bounds() {
    let mut f = fiche();
    let stiffness = f
        .terms
        .iter_mut()
        .find(|t| t.id == "axis1.stiffness")
        .unwrap();
    let deps = &mut stiffness.validity.as_mut().unwrap().depends_on;
    deps[1].at_measure = AtMeasure::Range {
        min: 280.0,
        max: 285.5,
    };
    let f = decode(&encode(&f).unwrap()).unwrap().fiche;
    let stiffness = f.terms.iter().find(|t| t.id == "axis1.stiffness").unwrap();
    let mut now = as_measured();
    for (kelvins, inside) in [
        (280.0, true),
        (285.5, true),
        (283.0, true),
        (279.9, false),
        (285.6, false),
    ] {
        now.set(Variable::Temperature, None, ConfigValue::Number(kelvins));
        assert_eq!(stiffness.judge(&now).in_domain(), inside, "{kelvins} K");
    }
}

#[test]
fn a_session_phase_from_another_recording_is_not_applied() {
    let f = fiche();
    let worm = f
        .terms
        .iter()
        .find(|t| t.id == "axis1.line.worm-1")
        .unwrap();
    let Some(TermValue::Line(line)) = &worm.value else {
        panic!()
    };
    let r1 = &f.lineage.recordings[0].sha256;
    let r2 = &f.lineage.recordings[1].sha256;
    // Its phase is referred to r2's angle: applied to r2 replayed, and to nothing else.
    assert_eq!(
        line.phase_origin,
        PhaseOrigin::Session {
            recording: "r2".into()
        }
    );
    assert!(
        line.phase_origin
            .applies(&f.lineage, AngleOrigin::Recording(r2))
    );
    assert!(
        !line
            .phase_origin
            .applies(&f.lineage, AngleOrigin::Recording(r1))
    );
    assert!(
        !line
            .phase_origin
            .applies(&f.lineage, AngleOrigin::Elsewhere)
    );
    assert!(
        !line
            .phase_origin
            .applies(&f.lineage, AngleOrigin::Electrical)
    );
    // The same for the harmonics of the full-step error.
    let full_step = f.terms.iter().find(|t| t.id == "axis1.full_step").unwrap();
    let Some(TermValue::FullStepError(fs)) = &full_step.value else {
        panic!()
    };
    for h in fs.points.iter().flat_map(|p| &p.harmonics) {
        assert!(!h.phase_origin.applies(&f.lineage, AngleOrigin::Elsewhere));
        assert!(
            h.phase_origin
                .applies(&f.lineage, AngleOrigin::Recording(r2))
        );
    }
    // An electrical phase applies to an electrical angle only.
    assert!(PhaseOrigin::Electrical.applies(&f.lineage, AngleOrigin::Electrical));
    assert!(!PhaseOrigin::Electrical.applies(&f.lineage, AngleOrigin::Recording(r2)));
}
