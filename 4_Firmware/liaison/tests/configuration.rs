// The configuration of the board's motors, read by `:GXCS#` and published by the liaison
// (`7_Docs/contrat-enregistrement.md` § 10, S1 and S2; `7_Docs/contrat-socket-liaison.md` §§ 3.1,
// 3.2): against the fake mount, a 240 whose motors start as its blank EEPROM sets them. What
// another tool writes is written on the USB port, or relayed as the hand controller would; a reply
// spoilt on the line is rewritten, as the tests of the commissioning rewrite theirs.

mod common;

use std::time::Duration;

use common::*;
use cyclops_fake_mount::{Direction, Port};
use cyclops_liaison::Config;
use cyclops_messages::liaison::{
    AxisConfiguration, Configuration, PointStatus, ReadCause, Session, event, why,
};
use serde_json::{Value, json};

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

/// The liaison on `board`, its session open, and a subscriber.
fn opened(board: &cyclops_fake_mount::Board) -> (Bench, Client) {
    let mut bench = Bench::new(board);
    let client = bench.subscriber();
    bench.run_until_identified(S(5));
    (bench, client)
}

/// The configuration as published now; it must be there.
fn configuration(bench: &mut Bench, client: &mut Client) -> Configuration {
    bench
        .published(client)
        .configuration
        .expect("the configuration published")
}

/// The events `configuration_changed` received.
fn changed(client: &mut Client) -> Vec<Value> {
    bodies(client, event::CONFIGURATION_CHANGED)
}

/// Values that differ from one axis to the other, written on the USB port as TeenAstro's tools do
/// (`Command_SX.cpp:575-770`): the low current, the backlash, the direction.
fn configure_each_axis_apart(board: &cyclops_fake_mount::Board) {
    usb(board, b":SXMcR,500#", b"1");
    usb(board, b":SXMcD,700#", b"1");
    usb(board, b":SXMBR,300#", b"1");
    usb(board, b":SXMBD,45#", b"1");
    usb(board, b":SXMRD,1#", b"1");
}

// --- the fiche's decoder, the judge of the form `V` ------------------------------------------

/// A fiche of the format 1.0 (`7_Docs/contrat-fiche.md`), as small as its rules allow: every term
/// of both axes `not_measured`, but the ratio, whose validity depends on `deps(axis)`. Built here
/// rather than read from the contract's example, which a mutation run's copy of `4_Firmware/` does
/// not hold: what judges the forms is the decoder, not the example.
fn fiche(deps: impl Fn(&str) -> Vec<Value>) -> Vec<u8> {
    let not_measured = json!({"state": "not_measured", "needs": [{"kind": "protocol", "protocol": "turns_at_rate"}]});
    let mut terms = Vec::new();
    for axis in ["axis1", "axis2"] {
        let attached = json!({"state": "attached", "stage": "s1"});
        for (name, kind, domain, attachment) in [
            ("backlash", "backlash", "scalar", Some(attached.clone())),
            (
                "full_step",
                "full_step_error",
                "motor_angle",
                Some(json!({"state": "attached", "stage": "motor"})),
            ),
            (
                "geometric_residual",
                "geometric_residual",
                "axis_position",
                None,
            ),
            (
                "line",
                "line",
                "motor_angle",
                Some(
                    json!({"state": "attached", "stage": "s1", "part": "input_shaft", "harmonic": 1, "expected_k": 1}),
                ),
            ),
            ("resonance", "resonance", "scalar", None),
            ("stiffness", "stiffness", "scalar", Some(attached.clone())),
        ] {
            let mut t = json!({"id": format!("{axis}.{name}"), "axis": axis, "kind": kind, "domain": domain, "status": not_measured});
            if let Some(a) = attachment {
                t["attachment"] = a;
            }
            terms.push(t);
        }
        terms.push(json!({
            "id": format!("{axis}.ratio"), "axis": axis, "kind": "ratio", "domain": "scalar",
            "status": {"state": "reported", "why": "below_budget"},
            "value": {"motor_turns_per_axis_turn": {"est": 720.0, "sigma": 0.001}},
            "effect": {"sky_peak_rad": 1e-8, "sky_rms_rad": 7e-9, "pixels": {"state": "computed", "peak": 0.002}, "verdict": {"state": "judged", "budget": "holding", "result": "within"}},
            "provenance": {"recordings": ["r1"], "protocol": "long_holding", "sources": [{"kind": "board"}]},
            "validity": {"depends_on": deps(axis)},
        }));
    }
    terms.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let chain = |role: &str| json!({"role": role, "chain": {"origin": "declared", "stages": [{"id": "s1", "type": "worm", "ratio": {"state": "declared", "value": 180}}]}});
    let zero = "0".repeat(64);
    serde_json::to_vec(&json!({
        "format": "cyclops-fiche", "format_version": "1.0",
        "mount": {"id": "fake-mount", "family": "eq"},
        "lineage": {
            "parent": {"state": "none"},
            "algorithm": {"software": "liaison-tests", "version": "0.1.0"},
            "recordings": [{"id": "r1", "name": "r.cyrec", "bytes": 1, "sha256": zero, "utc": {"state": "not_established"}}],
            "declaration": {"state": "declared", "sha256": zero},
            "budget": {"holding": {"state": "given", "rms_rad": 2.4e-6, "exposure_s": 300}, "pointing": {"state": "given", "peak_rad": 4.8e-5}},
            "imaging": {"state": "given", "scale_rad_per_px": 5.8e-6},
        },
        "axes": {"axis1": chain("ra"), "axis2": chain("dec")},
        "terms": terms, "prescriptions": [], "settings": [],
    }))
    .unwrap()
}

/// Each variable of an axis, its value taken as published, as `equals` of a dependency.
fn equals(axis: &str, published: &AxisConfiguration) -> Vec<Value> {
    let values = serde_json::to_value(published).unwrap();
    let values = values.as_object().unwrap();
    assert_eq!(
        values.keys().collect::<Vec<_>>().len(),
        cyclops_liaison::commissioning::VARIABLES.len()
    );
    values
        .iter()
        .map(|(variable, v)| json!({"variable": variable, "axis": axis, "at_measure": {"state": "known", "equals": v}}))
        .collect()
}

// --- S1: published, by axis, in the form of the fiche ------------------------------------------

/// Values written on the USB port that differ from one axis to the other are found, each at its
/// axis, in the state published after the opening — axis 1 motor 1, axis 2 motor 2 (CT § 3.1) —,
/// with the date and the cause of their reading. Every value, taken as published as `equals` of a
/// dependency, is accepted by the fiche's decoder; `driver`, read in the commissioning, too.
#[test]
fn the_configuration_is_published_by_axis_in_the_form_of_the_fiche() {
    let board = altaz_board();
    configure_each_axis_apart(&board);
    let (mut bench, mut client) = opened(&board);
    let state = bench.published(&mut client);
    let c = state.configuration.expect("read at the opening");
    let (a1, a2) = (&c.axis1, &c.axis2);
    assert_eq!((a1.current.low_ma, a2.current.low_ma), (500, 700));
    assert_eq!(
        (a1.backlash_setting.arcsec, a2.backlash_setting.arcsec),
        (300, 45)
    );
    assert_eq!((a1.reversed, a2.reversed), (false, true));
    // The blank EEPROM's (`EEPROM.cpp:677-695`), the same on both: 1 800 × 1000, 200, 1/16.
    for a in [a1, a2] {
        assert_eq!(
            (a.reduction, a.steps_per_turn, a.microsteps),
            (1_800_000, 200, 4)
        );
    }
    // What the single readings of the board give, axis by axis.
    for (a, letter) in [(a1, 'R'), (a2, 'D')] {
        let int = |frame: String| -> u64 {
            let reply = usb_any(&board, frame.as_bytes());
            String::from_utf8_lossy(&reply[..reply.len() - 1])
                .parse()
                .unwrap()
        };
        assert_eq!(u64::from(a.current.high_ma), int(format!(":GXMC{letter}#")));
        assert_eq!(
            u64::from(a.backlash_setting.rate),
            int(format!(":GXMb{letter}#"))
        );
        assert_eq!(u64::from(a.silent), int(format!(":GXMm{letter}#")));
    }
    assert_eq!(c.cause, ReadCause::Opening);
    assert!(c.read_at_ns > 0);
    let opened_at = match state.session {
        Session::Identified { since_ns } => since_ns,
        s => panic!("{s:?}"),
    };
    assert!(c.read_at_ns >= opened_at, "read in the session");

    let hw = state.commissioning.points.hardware.read.expect("read");
    let driver = json!({"variable": "driver", "at_measure": {"state": "known", "equals": {"axis_driver": hw.driver, "board": hw.board}}});
    let doc = fiche(|axis| {
        let mut deps = equals(axis, if axis == "axis1" { a1 } else { a2 });
        deps.push(driver.clone());
        deps
    });
    if let Err(e) = cyclops_fiche::decode(&doc) {
        panic!("the decoder of the fiche refuses a value as published: {e}");
    }
    // The decoder judges: the same fiche with a value out of its form is refused.
    let doc = fiche(|axis| {
        let mut deps = equals(axis, a1);
        deps[0]["at_measure"]["equals"]["read_at_ns"] = json!(c.read_at_ns);
        deps
    });
    let refused = cyclops_fiche::decode(&doc).expect_err("a field the form has not");
    assert!(refused.to_string().contains("depends_on"), "{refused}");
    bench.assert_only_readings();
}

// --- absent until read ---------------------------------------------------------------------------

/// Before the opening the state carries no configuration — `null`, not a zero —; after the loss
/// of the session, by a cut of the line then by a restart of the board, none again until the
/// reopening reads it.
#[test]
fn the_configuration_is_absent_until_read_and_from_a_loss_of_the_session() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    assert_eq!(bench.state().configuration, None);
    let mut client = bench.subscriber();
    let (_, first) = client.states().into_iter().next().expect("a state");
    assert!(!matches!(first.session, Session::Identified { .. }));
    assert_eq!(first.configuration, None);
    assert_eq!(
        serde_json::to_value(&first).unwrap()["configuration"],
        Value::Null
    );
    bench.run_until_identified(S(5));
    assert!(bench.state().configuration.is_some());

    board.cut_line(Port::Shc, Direction::FromBoard, true);
    bench.run_until(S(5), "the session lost", |s| {
        matches!(s.session, Session::Mute { .. })
    });
    assert_eq!(bench.published(&mut client).configuration, None);
    board.cut_line(Port::Shc, Direction::FromBoard, false);
    bench.run_until_identified(S(10));
    assert_eq!(
        configuration(&mut bench, &mut client).cause,
        ReadCause::Opening
    );

    board.restart(S(2)).unwrap();
    bench.run_until(S(5), "the session lost at the restart", |s| {
        matches!(s.session, Session::Mute { .. })
    });
    assert_eq!(bench.published(&mut client).configuration, None);
    bench.run_until_identified(S(15));
    assert_eq!(
        configuration(&mut bench, &mut client).cause,
        ReadCause::Opening
    );
    bench.assert_only_readings();
}

// --- one reading -------------------------------------------------------------------------------

/// `:GXCS#` is the one frame that reads the configuration and the microsteps: on each reading —
/// the opening, a relayed frame —, the exponents of the commissioning's point are those of the
/// configuration, at the same date.
#[test]
fn the_microsteps_point_and_the_configuration_are_one_reading() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let check = |bench: &mut Bench, client: &mut Client| {
        let state = bench.published(client);
        let c = state.configuration.expect("read");
        let m = state.commissioning.points.microsteps;
        let r = m.read.expect("read");
        assert_eq!((r.axis1, r.axis2), (c.axis1.microsteps, c.axis2.microsteps));
        assert_eq!(m.read_at_ns, Some(c.read_at_ns));
        assert_eq!(state.commissioning.read_at_ns, Some(c.read_at_ns));
        c
    };
    let at_opening = check(&mut bench, &mut client);
    let mut h = bench.handset();
    let mark = bench.mark();
    assert_eq!(bench.ask(&mut h, b":SXMMR,8#", S(1)), b"1");
    let after = bench.frames_since(mark);
    let at = after.iter().position(|f| f == ":SXMMR,8#").unwrap();
    assert!(after[at + 1..].contains(&":GXCS#".to_string()), "{after:?}");
    assert!(!after.iter().any(|f| f.starts_with(":GXMM")), "{after:?}");
    let relayed = check(&mut bench, &mut client);
    assert_eq!(
        (relayed.axis1.microsteps, relayed.cause),
        (8, ReadCause::Relay)
    );
    assert!(relayed.read_at_ns > at_opening.read_at_ns);
}

// --- S2: an event at each change ------------------------------------------------------------------

/// The opening is a change, from nothing, on each axis, every value; the periodic re-readings that
/// change nothing say nothing; a change made on the USB port by another tool is said at the next
/// `‹relecture mise en service›`, cause `period`, on its axis, before and after.
#[test]
fn a_change_made_on_the_usb_port_is_said_at_the_period_and_a_reading_without_change_says_nothing() {
    let board = altaz_board();
    let mut bench = Bench::new(&board);
    let mut client = bench.subscriber();
    bench.run_until_identified(S(5));
    bench.run(MS(300));
    let opening = changed(&mut client);
    assert_eq!(opening.len(), 2, "{opening:?}");
    let c = bench.state().configuration.unwrap();
    for (e, axis, published) in [
        (&opening[0], "axis1", &c.axis1),
        (&opening[1], "axis2", &c.axis2),
    ] {
        assert_eq!((&e["axis"], &e["cause"]), (&json!(axis), &json!("opening")));
        assert_eq!(e["read_at_ns"], json!(c.read_at_ns));
        let changes = e["changes"].as_object().unwrap();
        assert_eq!(changes.len(), 7, "{changes:?}");
        let values = serde_json::to_value(published).unwrap();
        for (variable, change) in changes {
            assert_eq!(change["before"], Value::Null, "{variable}");
            assert_eq!(change["after"], values[variable], "{variable}");
        }
    }

    let period = Config::default().commissioning;
    client.received.clear();
    let mark = bench.write_mark();
    bench.run(period * 2 + MS(500));
    let rereads = bench
        .writes_since(mark)
        .iter()
        .filter(|(_, f)| f == ":GXCS#")
        .count();
    assert_eq!(rereads, 2);
    assert_eq!(changed(&mut client), [] as [Value; 0], "nothing changed");
    assert!(bench.state().configuration.unwrap().read_at_ns > c.read_at_ns);

    usb(&board, b":SXMBD,120#", b"1");
    client.received.clear();
    bench.run_until(period + MS(500), "read again", |s| {
        s.configuration
            .as_ref()
            .unwrap()
            .axis2
            .backlash_setting
            .arcsec
            == 120
    });
    bench.run(MS(300));
    let e = changed(&mut client);
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(
        (&e[0]["axis"], &e[0]["cause"]),
        (&json!("axis2"), &json!("period"))
    );
    assert_eq!(
        e[0]["changes"],
        json!({"backlash_setting": {"before": {"arcsec": 0, "rate": 16}, "after": {"arcsec": 120, "rate": 16}}})
    );
    bench.assert_only_readings();
}

/// A relayed frame that changes the configuration, the low current of axis 1, is read again at
/// once and said, cause `relay`, before the hand controller's next frame. `:SXMm`, relayed, writes
/// the EEPROM alone (`Command_SX.cpp:703-717`): the motor runs in its mode until the board
/// restarts, and the reading shows no change — the configuration published is the one that runs
/// (decision 4 of #370); the reopening after a restart shows the new mode.
#[test]
fn a_relayed_frame_that_changes_the_configuration_is_said_cause_relay() {
    let board = altaz_board();
    let (mut bench, mut client) = opened(&board);
    let mut h = bench.handset();
    let before = bench.state().configuration.unwrap().axis1.current;
    client.drain();
    client.received.clear();
    assert_eq!(bench.ask(&mut h, b":SXMcR,600#", S(1)), b"1");
    let after = bench.state().configuration.unwrap();
    assert_eq!(after.axis1.current.low_ma, 600);
    assert_eq!(after.cause, ReadCause::Relay);
    let e = changed(&mut client);
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(
        (&e[0]["axis"], &e[0]["cause"]),
        (&json!("axis1"), &json!("relay"))
    );
    assert_eq!(
        e[0]["changes"],
        json!({"current": {
            "before": {"low_ma": before.low_ma, "high_ma": before.high_ma},
            "after": {"low_ma": 600, "high_ma": before.high_ma},
        }})
    );

    let silent = after.axis2.silent;
    let mode = if silent { "0" } else { "1" };
    client.received.clear();
    let frame = format!(":SXMmD,{mode}#");
    assert_eq!(bench.ask(&mut h, frame.as_bytes(), S(1)), b"1");
    let c = bench.state().configuration.unwrap();
    assert_eq!(
        (c.axis2.silent, c.cause),
        (silent, ReadCause::Relay),
        "read, unchanged"
    );
    assert_eq!(changed(&mut client), [] as [Value; 0]);
    drop(h);
    board.restart(S(2)).unwrap();
    client.received.clear();
    bench.run_until(S(5), "the session lost at the restart", |s| {
        matches!(s.session, Session::Mute { .. })
    });
    bench.run_until_identified(S(15));
    bench.run(MS(300));
    assert_eq!(bench.state().configuration.unwrap().axis2.silent, !silent);
    let e = changed(&mut client);
    assert!(
        e.iter()
            .any(|e| e["axis"] == "axis2" && e["changes"]["silent"]["after"] == json!(!silent)),
        "{e:?}"
    );
}

// --- a reply that is not one ---------------------------------------------------------------------

/// A `:GXCS#` whose byte 89 is not the XOR of bytes 0 to 88, or that is not 120 characters then
/// `#`, publishes none of its values. The microsteps' point does what a failed reading does —
/// `unread`, `read_failed` —; the configuration keeps the last one read well, its date and its
/// cause, and says nothing. The next reading done well reads the point again.
#[test]
fn a_reply_that_is_not_one_keeps_the_configuration_and_leaves_the_point_unread() {
    for (spoil, what) in [
        (
            (|mut r: Vec<u8>| {
                r[0] = if r[0] == b'A' { b'B' } else { b'A' };
                r
            }) as fn(Vec<u8>) -> Vec<u8>,
            "its checksum",
        ),
        (
            |mut r: Vec<u8>| {
                r.remove(0);
                r
            },
            "its length",
        ),
    ] {
        let board = altaz_board();
        // The opening's reply passes, the first periodic re-reading's is spoilt.
        let mut n = 0;
        rewrite_reply(&board, b":GXCS#", move |reply| {
            n += 1;
            if n == 2 { spoil(reply) } else { reply }
        });
        let (mut bench, mut client) = opened(&board);
        let read = configuration(&mut bench, &mut client);
        client.drain();
        client.received.clear();
        let period = Config::default().commissioning;
        bench.run_until(period + MS(500), "the re-reading failed", |s| {
            s.commissioning.points.microsteps.status == PointStatus::Unread
        });
        let state = bench.published(&mut client);
        let m = &state.commissioning.points.microsteps;
        assert_eq!(m.why.as_deref(), Some(why::READ_FAILED), "{what}");
        assert_eq!(
            state.configuration.as_ref(),
            Some(&read),
            "{what}: kept, its date"
        );
        assert_eq!(changed(&mut client), [] as [Value; 0], "{what}");
        assert!(state.exchanges.invalid_replies >= 1, "{what}");
        bench.run_until(period + MS(500), "read again", |s| {
            s.commissioning.points.microsteps.status == PointStatus::NotDone
        });
        let again = bench.state().configuration.unwrap();
        assert!(again.read_at_ns > read.read_at_ns, "{what}");
        assert_eq!((&again.axis1, &again.axis2), (&read.axis1, &read.axis2));
        assert_eq!(
            changed(&mut client),
            [] as [Value; 0],
            "{what}: nothing changed"
        );
        untamper(&board);
    }

    // Spoilt at the opening: absent, until a reading succeeds — said then, from nothing.
    let board = altaz_board();
    let mut first = true;
    rewrite_reply(&board, b":GXCS#", move |mut reply| {
        if std::mem::take(&mut first) {
            reply[0] ^= 0x01;
        }
        reply
    });
    let (mut bench, mut client) = opened(&board);
    let state = bench.published(&mut client);
    assert!(matches!(state.session, Session::Identified { .. }));
    assert_eq!(state.configuration, None);
    assert_eq!(changed(&mut client), [] as [Value; 0]);
    let period = Config::default().commissioning;
    bench.run_until(period + MS(500), "read at the period", |s| {
        s.configuration.is_some()
    });
    bench.run(MS(300));
    let e = changed(&mut client);
    assert_eq!(e.len(), 2, "{e:?}");
    assert!(
        e.iter()
            .all(|e| e["cause"] == "period" && e["changes"]["reduction"]["before"].is_null())
    );
    untamper(&board);
}
