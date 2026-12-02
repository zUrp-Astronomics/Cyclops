// SOURCE: cyclops — 4_Firmware/lx200/tests/sequences.rs, the sequences of E8 played without a mount
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active
//
// The sequences of E8 § 5.3 that need no mount, played on the server through real sockets: S1, S2,
// S6, S7, S10, S13, S14, S15, and the server's side of S3, S4 and S11 (their board's side waits for
// point 3 of the daemon's plan, where the server is plugged on the liaison). Bytes as E8 writes
// them; durations scaled down where E8 says "10 minutes" (S1) — the rule is checked, not the
// endurance. Then what the journal must allow (rewriting a session as a sequence), the replies E8
// § 5.2 recommends, the clock not set, and the program's own arguments.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use cyclops_lx200::astro::{self, Equatorial};
use cyclops_lx200::codec;
use cyclops_lx200::journal::{self, Way};
use cyclops_lx200::mount::{GotoRefusal, MountType};
use cyclops_lx200::server::{SC_MEADE, ScReply, clock_unset};

/// The oracle the sequences measure positions with (`common::Separation`), on exact geometry:
/// moved with it from `astro.rs` (#167, #284).
#[test]
fn separations_of_exact_geometry() {
    let sep = |a: (f64, f64), b: (f64, f64)| {
        Equatorial::new(a.0, a.1).separation_arcsec(Equatorial::new(b.0, b.1))
    };
    // The pole and a point of the equator: 90°, 324 000″, whatever the right ascensions.
    for (ra_pole, ra) in [(0.0, 0.0), (0.0, 123.0), (271.5, 10.0)] {
        let got = sep((ra_pole, 90.0), (ra, 0.0));
        assert!((got - 324_000.0).abs() < 1e-6, "{got}");
    }
    // The pole and a point at Dec 20°: 70°.
    assert!((sep((0.0, 90.0), (200.0, 20.0)) - 252_000.0).abs() < 1e-6);
    // Two points of the equator: their difference of right ascension, 40°.
    assert!((sep((10.0, 0.0), (50.0, 0.0)) - 144_000.0).abs() < 1e-6);
    // Two points of one meridian: their difference of declination, 40°.
    assert!((sep((30.0, 10.0), (30.0, 50.0)) - 144_000.0).abs() < 1e-6);
    // Opposite points: 180°.
    assert!((sep((0.0, 0.0), (180.0, 0.0)) - 648_000.0).abs() < 1e-6);
}

/// The bytes of `:GR#` and `:GD#` for a position, as this server and the board write them.
fn served(eq: Equatorial, high: bool) -> (Vec<u8>, Vec<u8>) {
    (
        format!("{}#", codec::double_to_hms(eq.ra_deg / 15.0, high)).into_bytes(),
        format!("{}#", codec::double_to_dms(eq.dec_deg, false, true, high)).into_bytes(),
    )
}

/// A J2000 position at the clock of the tests, JNow.
fn jnow(eq: Equatorial) -> Equatorial {
    astro::j2000_to_date(eq, astro::julian_date(evening()))
}

/// M81, 09:55:33 +69°03'55" J2000: circumpolar at Paris, above any minimum altitude at any hour.
fn m81() -> Equatorial {
    Equatorial::new(
        (9.0 + 55.0 / 60.0 + 33.0 / 3600.0) * 15.0,
        69.0 + 3.0 / 60.0 + 55.0 / 3600.0,
    )
}

fn read_position(c: &mut Client, prefix: &[u8]) -> Equatorial {
    let ra = c.ask(&[prefix, b":GR#"].concat());
    let dec = c.ask(&[prefix, b":GD#"].concat());
    Equatorial::new(
        codec::hms_to_double(&ra[..ra.len() - 1], true).unwrap() * 15.0,
        codec::dms_to_double(&dec[..dec.len() - 1], true, true).unwrap(),
    )
}

#[test]
fn s1_stellarium_reads_the_injected_position_at_its_pace() {
    let stub = StubMount::new(Some(m1()));
    let position = Arc::clone(&stub.position);
    let run = start_with(Box::new(stub), TestClock::at(evening()), ScReply::One, 2);
    let mut st = run.client(0);
    // E8: a pair every 0.5 s for 10 minutes; here 60 pairs, 10 ms apart, the position moved midway.
    // Every frame is answered, with the position injected at the time: none refused, none lost.
    // How fast is not judged here (the CI judges the code, not the machine's speed): Stellarium
    // waits 5 s, E8 aims at a few milliseconds, and that is for a measurement on the Pi.
    for i in 0..60 {
        let eq = if i < 30 { m1() } else { m81() };
        if i == 30 {
            *position.lock().unwrap() = Some(m81());
        }
        let (ra, dec) = served(eq, true);
        assert_eq!(st.ask(b"#:GR#"), ra);
        assert_eq!(st.ask(b"#:GD#"), dec);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(&served(m1(), true).0, b"05:34:32#");
    let notes = run.journal.notes(1);
    assert!(
        notes[0].starts_with("client stellarium: a lone '#'"),
        "{notes:?}"
    );
    assert!(
        !notes.iter().any(|n| n.contains("precision")),
        "no :U#: {notes:?}"
    );
}

#[test]
fn s2_u_switches_the_precision_of_its_own_connection_only() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let (mut a, mut b) = (run.client(0), run.client(1));
    assert_eq!(a.ask(b"#:GR#"), b"05:34:32#");
    a.tell(b"#:U#");
    assert_eq!(a.ask(b"#:GR#"), b"05:34.5#");
    assert_eq!(a.ask(b"#:GD#"), b"+22*00#");
    // The second connection, on the other port, stays in high precision.
    assert_eq!(b.ask(b"#:GR#"), b"05:34:32#");
    assert_eq!(b.ask(b"#:GD#"), b"+22*00:52#");
    a.tell(b"#:U#");
    assert_eq!(a.ask(b"#:GR#"), b"05:34:32#");
}

#[test]
fn s3_server_side_stellarium_goto_in_one_packet() {
    let run = start_sim(Duration::from_millis(400), TestClock::at(evening()));
    let mut st = run.client(0);
    st.send(b"#:Q#:Sr09:55:33#");
    assert_eq!(st.exactly(1), b"1");
    assert_eq!(st.ask1(b":Sd+69\xdf03:55#"), b"1");
    assert_eq!(st.ask1(b":MS#"), b"0");
    assert_eq!(st.ask(b"#:D#"), b"\x7f#");
    // The position served converges on the target while :D# says the goto is under way.
    let mut last = f64::INFINITY;
    let t = Instant::now();
    loop {
        let d = st.ask(b"#:D#");
        let p = read_position(&mut st, b"#");
        let sep = p.separation_arcsec(m81());
        assert!(sep <= last + 1.0, "{sep}″ after {last}″");
        last = sep;
        if d == b"#" {
            break;
        }
        assert_eq!(d, b"\x7f#");
        // A goto of 400 ms on the simulation's clock, the wall clock: past 20 s, it never ends.
        assert!(t.elapsed() < Duration::from_secs(20), "the goto never ends");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(st.ask(b"#:GR#"), b"09:55:33#");
    assert_eq!(st.ask(b"#:GD#"), b"+69*03:55#");
    let held = run.server.held_target().unwrap();
    assert!(held.separation_arcsec(m81()) < 1e-6);
    let notes = run.journal.notes(1).join("\n");
    assert!(notes.contains("goto (:MS#) accepted, 0"), "{notes}");
    assert!(
        notes.contains("stop (:Q#): no goto under way, nothing undone"),
        "{notes}"
    );
}

#[test]
fn s4_server_side_stellarium_sync_is_answered_and_measures_the_offset() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut st = run.client(0);
    st.tell(b"#:Q#");
    assert_eq!(st.ask1(b":Sr09:55:33#"), b"1");
    assert_eq!(st.ask1(b":Sd+69\xdf03:55#"), b"1");
    // Answered from the server's own state, never a board's `:CM#`: how fast is not judged here.
    assert_eq!(st.ask(b":CM#"), b"N/A#");
    // Target minus the position served, J2000: M81 minus M1. Nothing moved, nothing held.
    let (dra, ddec) = m81().offset_arcsec(m1());
    let text = run.journal.wait_for("sync (:CM#)");
    assert!(
        text.contains(&format!(
            "ΔRA·cosδ {dra:+.1}″, ΔDec {ddec:+.1}″ (J2000); not applied"
        )),
        "{text}"
    );
    assert_eq!(st.ask(b"#:GR#"), b"05:34:32#");
    assert_eq!(run.server.held_target(), None);
}

#[test]
fn s6_indi_connection_is_answered_from_the_server_s_state() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut indi = run.client(1);
    assert_eq!(indi.ask1(b"\x06"), b"A");
    let (ra, _) = served(jnow(m1()), true);
    assert_eq!(indi.ask(b":GR#"), ra);
    assert_eq!(indi.ask1(b"\x06"), b"A");
    assert_eq!(indi.ask(b":Gc#"), b"24#");
    assert_eq!(indi.ask(b":GM#"), b"Cyclops#");
    assert_eq!(indi.ask(b":GT#"), b"60.16427#");
    assert_eq!(indi.ask(b":Gt#"), b"+48*51#");
    // Meade's longitude, positive west: 2.35° E is -002*21.
    assert_eq!(indi.ask(b":Gg#"), b"-002*21#");
    assert_eq!(indi.ask(b":GG#"), b"+00.0#");
    assert_eq!(indi.ask(b":GL#"), b"21:00:00#");
    assert_eq!(indi.ask(b":GC#"), b"10/17/26#");
    let notes = run.journal.notes(1);
    assert!(notes[0].starts_with("client ack: an ACK"), "{notes:?}");
    assert!(notes.iter().all(|n| !n.contains("precision")), "{notes:?}");
}

#[test]
fn s7_time_and_place_pushed_by_indi_are_acknowledged_and_change_nothing() {
    for (form, sc) in [(ScReply::One, &b"1"[..]), (ScReply::Meade, SC_MEADE)] {
        let run = start_with(
            Box::new(cyclops_lx200::sim::SimMount::new(
                m1(),
                SITE,
                Duration::ZERO,
                -10.0,
            )),
            TestClock::at(evening()),
            form,
            1,
        );
        let mut indi = run.client(0);
        assert_eq!(indi.ask1(b"\x06"), b"A");
        assert_eq!(indi.ask1(b":SG+0.0#"), b"1");
        assert_eq!(indi.ask1(b":SL21:00:00#"), b"1");
        indi.send(b":SC10/16/26#");
        assert_eq!(indi.exactly(sc.len()), sc);
        assert_eq!(indi.within(Duration::from_millis(150)), b"");
        assert_eq!(indi.ask1(b":Sg-002*21#"), b"1");
        assert_eq!(indi.ask1(b":St+48*51#"), b"1");
        // INDI reads the Meade form as two strings up to '#': both are there.
        assert_eq!(SC_MEADE.iter().filter(|&&b| b == b'#').count(), 2);
        // The time and the place served are the system's and the launch's, unchanged.
        assert_eq!(indi.ask(b":GC#"), b"10/17/26#");
        assert_eq!(indi.ask(b":GL#"), b"21:00:00#");
        assert_eq!(indi.ask(b":Gt#"), b"+48*51#");
        assert_eq!(indi.ask(b":Gg#"), b"-002*21#");
        let notes = run.journal.notes(1).join("\n");
        assert!(
            notes.contains(&format!("answered in the form '{}'", form.name())),
            "{notes}"
        );
    }
}

#[test]
fn s10_arrows_and_speeds_have_no_reply_and_are_journaled() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut indi = run.client(0);
    assert_eq!(indi.ask1(b"\x06"), b"A");
    for frame in [
        &b":RC#"[..],
        b":Mn#",
        b":Qn#",
        b":RS#",
        b":Me#",
        b":Qe#",
        b":Q#",
    ] {
        indi.tell(frame);
    }
    let notes = run.journal.notes(1);
    let want = [
        "arrows' speed: Centre",
        "arrows: Start(North)",
        "arrows: Stop(North)",
        "arrows' speed: Max",
        "arrows: Start(East)",
        "arrows: Stop(East)",
        "stop (:Q#): no goto under way, nothing undone",
    ];
    assert_eq!(&notes[1..], &want, "{notes:?}");
    assert_eq!(indi.ask(b":GR#"), served(jnow(m1()), true).0);
}

#[test]
fn s11_server_side_refusals_answer_one_byte() {
    // Under the minimum altitude: `1`, alone.
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut st = run.client(0);
    assert_eq!(st.ask1(b"#:Q#:Sr12:00:00#"), b"1");
    assert_eq!(st.ask1(b":Sd-80*00:00#"), b"1");
    assert_eq!(st.ask1(b":MS#"), b"1");
    assert_eq!(st.within(Duration::from_millis(150)), b"");
    let notes = run.journal.notes(1).join("\n");
    assert!(
        notes.contains("goto (:MS#) refused, 1:") && notes.contains("under the minimum -10.00°"),
        "{notes}"
    );
    assert_eq!(run.server.held_target(), None);

    // No target posed by anyone: `2`, alone.
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut st = run.client(0);
    assert_eq!(st.ask1(b"#:MS#"), b"2");
    assert_eq!(st.within(Duration::from_millis(150)), b"");

    // The daemon's other refusals (no resolution yet...): `2`, alone; and before any position,
    // 0/0 is served. A mount of the tests behind the same boundary.
    let mut stub = StubMount::new(None);
    stub.refusal = Some(GotoRefusal::Other("no resolution yet".into()));
    let run = start_with(Box::new(stub), TestClock::at(evening()), ScReply::One, 1);
    let mut st = run.client(0);
    assert_eq!(st.ask(b"#:GR#"), b"00:00:00#");
    assert_eq!(st.ask(b"#:GD#"), b"+00*00:00#");
    assert_eq!(st.ask1(b"#:Sr09:55:33#"), b"1");
    assert_eq!(st.ask1(b":Sd+69*03:55#"), b"1");
    assert_eq!(st.ask1(b":MS#"), b"2");
    assert_eq!(st.within(Duration::from_millis(150)), b"");
    assert_eq!(st.ask(b":CM#"), b"N/A#");
    let text = run.journal.wait_for("nothing measured");
    assert!(
        text.contains("refused, 2:") && text.contains("no resolution yet"),
        "{text}"
    );
}

#[test]
fn s13_robustness() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut c = run.client(0);
    let gr = served(jnow(m1()), true).0;
    let mut other = run.client(1);
    assert_eq!(other.ask1(b"\x06"), b"A");

    c.tell(b"#");
    assert_eq!(
        c.ask(b"xyz:GR#"),
        served(m1(), true).0,
        "bytes before ':' skipped"
    );
    // (The lone '#' made this connection Stellarium's: J2000.)
    assert_eq!(c.ask(b"\r\n :G R#\r\n"), served(m1(), true).0);
    assert_eq!(
        c.ask(b":G\x06R#"),
        served(m1(), true).0,
        "an ACK in a frame is dropped"
    );
    let mut long = vec![b':'];
    long.extend(std::iter::repeat_n(b'G', 98));
    long.push(b'#');
    c.tell(&long);
    assert_eq!(c.ask(b":GZZ#"), b"#");
    c.tell(b":XYZ#");
    assert_eq!(c.ask(b":GR#"), served(m1(), true).0);

    // A connection cut in the middle of a frame: the others go on.
    let mut cut = run.client(0);
    cut.send(b":GR");
    drop(cut);
    assert_eq!(other.ask(b":GR#"), gr);

    // Four clients at 4 Hz, together.
    let addr = run.addrs[0];
    let threads: Vec<_> = (0..4)
        .map(|i| {
            std::thread::spawn(move || {
                let mut c = Client::connect(addr);
                for _ in 0..8 {
                    let (ra, dec) = served(m1(), true);
                    assert_eq!(c.ask(b"#:GR#"), ra, "client {i}");
                    assert_eq!(c.ask(b"#:GD#"), dec, "client {i}");
                    std::thread::sleep(Duration::from_millis(250));
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(other.ask(b":GR#"), gr);
    let text = run.journal.wait_for("closed by the client");
    assert!(
        text.contains("a frame longer than 64 bytes, dropped without reply"),
        "{text}"
    );
    assert!(text.contains("unknown frame: no reply"), "{text}");
}

#[test]
fn s14_one_connection_per_frame_makes_the_right_goto() {
    let clock = TestClock::at(evening());
    let run = start_sim(Duration::ZERO, clock);
    // :Sr on a socket, :Sd on a second, :MS# on a third: no sign, JNow.
    let mut a = run.client(0);
    assert_eq!(a.ask1(b":Sr09:55:33#"), b"1");
    drop(a);
    let mut b = run.client(1);
    assert_eq!(b.ask1(b":Sd+69*03:55#"), b"1");
    drop(b);
    let mut c = run.client(0);
    assert_eq!(c.ask1(b":MS#"), b"0");
    let posed = Equatorial::new(m81().ra_deg, m81().dec_deg);
    let want = astro::date_to_j2000(posed, astro::julian_date(evening()));
    let held = run.server.held_target().unwrap();
    assert!(held.separation_arcsec(want) < 1e-6, "{held:?} {want:?}");
    let text = run.journal.wait_for("goto (:MS#) accepted");
    assert!(
        text.contains("RA posed by c1 in JNow, Dec by c2 in JNow (this connection's own parts"),
        "{text}"
    );

    // A connection that posed its own target takes it, whatever was posed since elsewhere; one
    // that posed none takes the last posed by anyone.
    let mut own = run.client(0);
    assert_eq!(own.ask1(b":Sr05:34:32#"), b"1");
    assert_eq!(own.ask1(b":Sd+22*00:52#"), b"1");
    let mut later = run.client(1);
    assert_eq!(later.ask1(b":Sr09:55:33#"), b"1");
    assert_eq!(later.ask1(b":Sd+69*03:55#"), b"1");
    assert_eq!(own.ask1(b":MS#"), b"0");
    let held = run.server.held_target().unwrap();
    assert!(
        held.separation_arcsec(astro::date_to_j2000(m1(), astro::julian_date(evening()))) < 1e-6
    );
    let mut none = run.client(0);
    assert_eq!(none.ask1(b":MS#"), b"0");
    assert!(run.server.held_target().unwrap().separation_arcsec(want) < 1e-6);
}

#[test]
fn s15_each_client_in_its_epoch_one_held_target_in_j2000() {
    let jd = astro::julian_date(evening());
    // An object of the J2000 grid whose JNow position, written at LX200's resolution and read back,
    // is the same object to better than 0.5″: the two clients then pose the same object, each in
    // its epoch, and their targets must agree to 1″. (The precession shifts a whole second of RA
    // by almost a whole second: the residual moves with the declination, hence the search on both.)
    let mut chosen = None;
    for k in 0..4000 {
        let (j, i) = (f64::from(k / 20), f64::from(k % 20));
        let x = Equatorial::new(
            m1().ra_deg + i * 397.0 * 15.0 / 3600.0,
            m1().dec_deg + j * 37.0 / 3600.0,
        );
        let (ra, dec) = served(astro::j2000_to_date(x, jd), true);
        let read = Equatorial::new(
            codec::hms_to_double(&ra[..8], true).unwrap() * 15.0,
            codec::dms_to_double(&dec[..9], true, true).unwrap(),
        );
        let (dra, ddec) = astro::date_to_j2000(read, jd).offset_arcsec(x);
        if dra.abs() < 0.4 && ddec.abs() < 0.4 {
            chosen = Some((x, ra, dec));
            break;
        }
    }
    let (x, ra_now, dec_now) = chosen.expect("an object of the grid within 0.4″");
    let (ra_j2000, dec_j2000) = served(x, true);

    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut st = run.client(0);
    let mut indi = run.client(1);
    assert_eq!(indi.ask1(b"\x06"), b"A");
    st.tell(b"#");
    // Stellarium poses J2000, and goes.
    let frame = |head: &[u8], value: &[u8]| [head, &value[..value.len() - 1], b"#"].concat();
    assert_eq!(st.ask1(&frame(b":Sr", &ra_j2000)), b"1");
    assert_eq!(st.ask1(&frame(b":Sd", &dec_j2000)), b"1");
    assert_eq!(st.ask1(b":MS#"), b"0");
    let from_stellarium = run.server.held_target().unwrap();
    // INDI poses the same object in JNow, and goes.
    assert_eq!(indi.ask1(&frame(b":Sr", &ra_now)), b"1");
    assert_eq!(indi.ask1(&frame(b":Sd", &dec_now)), b"1");
    assert_eq!(indi.ask1(b":MS#"), b"0");
    let from_indi = run.server.held_target().unwrap();
    assert!(from_indi.separation_arcsec(from_stellarium) < 1.0);
    // The position served, now the held target: to each in its epoch.
    assert_eq!(st.ask(b"#:GR#"), ra_j2000);
    assert_eq!(st.ask(b"#:GD#"), dec_j2000);
    assert_eq!(indi.ask(b":GR#"), ra_now);
    assert_eq!(indi.ask(b":GD#"), dec_now);
    let notes = run.journal.text();
    assert!(
        notes.contains("client stellarium") && notes.contains("client ack"),
        "{notes}"
    );
}

#[test]
fn the_journal_rewrites_a_session_as_its_sequence() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut st = run.client(1);
    let session: [(&[u8], &[u8]); 5] = [
        (b"#:GR#", b"05:34:32#"),
        (b"#:GD#", b"+22*00:52#"),
        (b"#:Q#:Sr09:55:33#", b"1"),
        (b":Sd+69\xdf03:55#", b"1"),
        (b":MS#", b"0"),
    ];
    for (frame, reply) in session {
        st.send(frame);
        assert_eq!(st.exactly(reply.len()), reply);
    }
    run.journal.wait_for("tx \"0\"");
    let records = run.journal.records();
    let streams = journal::streams(&records);
    let port = run.addrs[1].port();
    let got: Vec<(Way, Vec<u8>)> = streams[&(port, 1)]
        .iter()
        .map(|e| (e.way, e.bytes.clone()))
        .collect();
    let want: Vec<(Way, Vec<u8>)> = session
        .iter()
        .flat_map(|(f, r)| [(Way::Rx, f.to_vec()), (Way::Tx, r.to_vec())])
        .collect();
    assert_eq!(got, want);
    // Each line says its instant, port and connection; the instants go forward.
    let instants: Vec<f64> = streams[&(port, 1)].iter().map(|e| e.mono).collect();
    assert!(instants.windows(2).all(|w| w[0] <= w[1]));
    assert!(
        records
            .iter()
            .any(|r| r.kind == "open" && r.port == Some(port) && r.conn == 1)
    );
}

#[test]
fn the_recommended_frames_are_served() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut c = run.client(0);
    assert_eq!(c.ask1(b"\x06"), b"A");
    let jd = astro::julian_date(evening());
    let lst = astro::lst_deg(jd, SITE.longitude_east_deg);
    let (alt, az) = astro::alt_az(jnow(m1()), lst, SITE.latitude_deg);
    assert_eq!(
        c.ask(b":GA#"),
        format!("{}#", codec::double_to_dms(alt, false, true, true)).as_bytes()
    );
    assert_eq!(
        c.ask(b":GZ#"),
        format!("{}#", codec::double_to_dms(az, true, false, true)).as_bytes()
    );
    assert_eq!(
        c.ask(b":GS#"),
        format!("{}#", codec::double_to_hms(lst / 15.0, true)).as_bytes()
    );
    assert_eq!(c.ask1(b":Sr09:55:33#"), b"1");
    assert_eq!(c.ask1(b":Sd+69*03:55#"), b"1");
    assert_eq!(c.ask(b":Gr#"), b"09:55:33#");
    assert_eq!(c.ask(b":Gd#"), b"+69*03:55#");
    assert_eq!(c.ask(b":GVP#"), b"Cyclops#");
    assert_eq!(
        c.ask(b":GVN#"),
        format!("{}#", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert_eq!(c.ask(b":GVD#"), b"Oct 17 2026#");
    assert_eq!(c.ask(b":GVT#"), b"00:00:00#");
    assert_eq!(c.ask(b":GW#"), b"AT2#");
    assert_eq!(c.ask(b":Gtf#"), b"+48*51:00#");
    assert_eq!(c.ask(b":Ggf#"), b"-002*21:00#");
    for frame in [&b":hP#"[..], b":AA#", b":AP#", b":AL#", b":Mgn0500#"] {
        c.tell(frame);
    }
    // Each of INDI's write-only frames is known as such, not as an unknown frame.
    let notes = run.journal.notes(1);
    assert_eq!(
        &notes[notes.len() - 5..],
        ["written without reading by INDI: ignored, no reply"; 5],
        "{notes:?}"
    );
}

#[test]
fn a_clock_not_set_is_said_at_each_conversion() {
    // The Pi without NTP: 1970.
    let clock = TestClock::at(1000.0);
    let run = start_sim(Duration::ZERO, Arc::clone(&clock) as _);
    let mut indi = run.client(0);
    assert_eq!(indi.ask1(b"\x06"), b"A");
    indi.ask(b":GR#");
    indi.ask(b":GD#");
    run.journal.wait_for("tx \"+");
    let text = run.journal.text();
    assert!(
        text.contains("clock 1970-01-01T00:16:40.000000Z (NOT SET"),
        "{text}"
    );
    assert_eq!(
        text.matches("clock not set (system time 1970-01-01T00:16:40.000000Z)")
            .count(),
        2,
        "{text}"
    );
    // Set: no more.
    clock.set(evening());
    indi.ask(b":GR#");
    assert_eq!(run.journal.text().matches("clock not set").count(), 2);
    // A J2000 client converts nothing, and is told nothing.
    clock.set(1000.0);
    let mut st = run.client(1);
    st.ask(b"#:GR#");
    assert!(run.journal.notes(2).iter().all(|n| !n.contains("clock")));
}

#[test]
fn the_program_listens_on_4030_and_9999_by_default_and_checks_its_arguments() {
    let exe = env!("CARGO_BIN_EXE_cyclops-lx200");
    let out = std::process::Command::new(exe)
        .args([
            "--position",
            "83.633333,22.014444",
            "--site",
            "48.85,2.35",
            "--check",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("listen 0.0.0.0:4030 0.0.0.0:9999"), "{text}");
    assert!(text.contains("sc_reply one"), "{text}");
    let out = std::process::Command::new(exe)
        .args([
            "--position",
            "83.6,22.0",
            "--site",
            "48.85,2.35",
            "--sc-reply",
            "meade",
            "--check",
        ])
        .output()
        .unwrap();
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("sc_reply meade")
    );
    for bad in [
        &["--site", "48.85,2.35"][..],
        &["--position", "400,0", "--site", "48.85,2.35"],
        &[
            "--position",
            "83.6,22.0",
            "--site",
            "48.85,2.35",
            "--sc-reply",
            "two",
        ],
    ] {
        let out = std::process::Command::new(exe)
            .args(bad)
            .arg("--check")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
    }
    let spy = env!("CARGO_BIN_EXE_cyclops-lx200-spy");
    let out = std::process::Command::new(spy)
        .arg("--version")
        .output()
        .unwrap();
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .starts_with("cyclops-lx200-spy ")
    );
}

#[test]
fn every_arrow_and_speed_is_read_and_an_unknown_one_is_not() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut indi = run.client(0);
    assert_eq!(indi.ask1(b"\x06"), b"A");
    // None has a reply: the first reply that comes is :GVP#'s.
    let frames: [&[u8]; 14] = [
        b":Ms#", b":Qs#", b":Mw#", b":Qw#", b":R0#", b":R1#", b":R2#", b":R3#", b":R4#", b":RG#",
        b":RM#", b":Mx#", b":Qx#", b":R9#",
    ];
    assert_eq!(
        indi.ask(&[&frames.concat()[..], b":GVP#"].concat()),
        b"Cyclops#"
    );
    let notes = run.journal.notes(1);
    let want = [
        "arrows: Start(South)",
        "arrows: Stop(South)",
        "arrows: Start(West)",
        "arrows: Stop(West)",
        "arrows' speed: Index(0)",
        "arrows' speed: Index(1)",
        "arrows' speed: Index(2)",
        "arrows' speed: Index(3)",
        "arrows' speed: Index(4)",
        "arrows' speed: Guide",
        "arrows' speed: Find",
        "unknown frame: no reply",
        "unknown frame: no reply",
        "unknown frame: no reply",
    ];
    assert_eq!(&notes[1..], &want, "{notes:?}");
}

#[test]
fn a_sign_after_recognition_is_noted_once_and_changes_nothing() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut c = run.client(0);
    let gr = served(jnow(m1()), true).0;
    // No sign before the first frame: another client, JNow.
    assert_eq!(c.ask(b":GR#"), gr);
    c.tell(b"#");
    c.tell(b"#");
    assert_eq!(c.ask1(b"\x06"), b"A");
    assert_eq!(c.ask1(b"\x06"), b"A");
    assert_eq!(c.ask(b":GR#"), gr, "the epoch kept");
    let notes = run.journal.notes(1);
    let count = |text: &str| notes.iter().filter(|n| n.as_str() == text).count();
    assert_eq!(
        count("sign after recognition: a lone '#' on a connection recognised as other (kept JNow)"),
        1,
        "{notes:?}"
    );
    assert_eq!(
        count("sign after recognition: an ACK on a connection recognised as other (kept JNow)"),
        1,
        "{notes:?}"
    );
    // The mount has a position from the start: nothing to say of its absence.
    assert!(
        notes.iter().all(|n| !n.contains("no position")),
        "{notes:?}"
    );
}

#[test]
fn a_german_mount_is_served_as_teenastro_serves_it() {
    // #267: the ACK and the first byte of `:GW#` are the board's letter for the `Mount`'s type
    // (`Command_ACK.cpp:11-27`, `Command_G.cpp:267-275`); `G` for a German equatorial mount.
    let run = start_with(
        Box::new(
            cyclops_lx200::sim::SimMount::new(m1(), SITE, Duration::ZERO, -10.0)
                .with_mount_type(MountType::GermanEquatorial),
        ),
        TestClock::at(evening()),
        ScReply::One,
        1,
    );
    let mut indi = run.client(0);
    assert_eq!(indi.ask1(b"\x06"), b"G");
    assert_eq!(indi.ask(b":GW#"), b"GT2#");
    assert_eq!(indi.ask1(b"\x06"), b"G");
    // The rest of the conversation does not depend on the type: it changes these two replies only.
    let (ra, dec) = served(jnow(m1()), true);
    assert_eq!(indi.ask(b":GR#"), ra);
    assert_eq!(indi.ask(b":GD#"), dec);
    let program = run.journal.wait_for("mount type");
    assert!(
        program.contains("; mount type gem (ACK 'G'); "),
        "{program}"
    );
}

#[test]
fn every_mount_type_gives_its_letter_to_the_ack_and_to_gw() {
    for (mount_type, letter) in [
        (MountType::AltAz, b'A'),
        (MountType::ForkAltAz, b'A'),
        (MountType::Fork, b'P'),
        (MountType::GermanEquatorial, b'G'),
    ] {
        for position in [Some(m1()), None] {
            let mut stub = StubMount::new(position);
            stub.mount_type = mount_type;
            let run = start_with(Box::new(stub), TestClock::at(evening()), ScReply::One, 1);
            let mut c = run.client(0);
            assert_eq!(c.ask1(b"\x06"), [letter], "{mount_type:?}");
            let rest: &[u8] = if position.is_some() { b"T2#" } else { b"N1#" };
            assert_eq!(
                c.ask(b":GW#"),
                [&[letter][..], rest].concat(),
                "{mount_type:?}"
            );
        }
    }
}

#[test]
fn a_mount_without_a_position_is_said_once() {
    let run = start_with(
        Box::new(StubMount::new(None)),
        TestClock::at(evening()),
        ScReply::One,
        1,
    );
    let mut st = run.client(0);
    assert_eq!(st.ask(b"#:GR#"), b"00:00:00#");
    assert_eq!(st.ask(b"#:GD#"), b"+00*00:00#");
    assert_eq!(st.ask(b"#:GR#"), b"00:00:00#");
    let notes = run.journal.notes(1);
    assert_eq!(
        notes
            .iter()
            .filter(|n| n.as_str() == "no position to serve yet: 00:00:00 +00*00:00 served")
            .count(),
        1,
        "{notes:?}"
    );
}

#[test]
fn a_target_of_mixed_parts_and_epochs_is_said_and_served_converted() {
    let run = start_sim(Duration::ZERO, TestClock::at(evening()));
    let mut st = run.client(0);
    let mut indi = run.client(1);
    st.tell(b"#");
    assert_eq!(indi.ask1(b"\x06"), b"A");
    // The RA posed by Stellarium (c1, J2000), the Dec by INDI (c2, JNow).
    assert_eq!(st.ask1(b":Sr09:55:33#"), b"1");
    assert_eq!(indi.ask1(b":Sd+69*03:55#"), b"1");
    // Each is served the target its own :MS# would take — c1's RA and c2's Dec, both read in the
    // RA's epoch, J2000 — in its own epoch: as posed to Stellarium, converted to INDI.
    assert_eq!(st.ask(b":Gr#"), b"09:55:33#");
    assert_eq!(st.ask(b":Gd#"), b"+69*03:55#");
    let (ra, dec) = served(jnow(m81()), true);
    assert_eq!(indi.ask(b":Gr#"), ra);
    assert_eq!(indi.ask(b":Gd#"), dec);
    // The goto of c1: its own RA, the last Dec posed by anyone; the journal says so, with the
    // target's coordinates.
    assert_eq!(st.ask1(b":MS#"), b"0");
    let text = run.journal.wait_for("goto (:MS#) accepted");
    assert!(
        text.contains(
            "goto (:MS#) accepted, 0: RA 148.887500° Dec +69.065278° J2000 (RA posed by c1 in \
             J2000, Dec by c2 in JNow (this connection's own parts, the others the last posed by \
             anyone); epochs differ: both read in J2000); the held target now"
        ),
        "{text}"
    );
}

#[test]
fn q_stops_a_goto_under_way_where_it_is() {
    let run = start_sim(Duration::from_secs(60), TestClock::at(evening()));
    let mut st = run.client(0);
    st.tell(b"#");
    assert_eq!(st.ask1(b":Sr09:55:33#"), b"1");
    assert_eq!(st.ask1(b":Sd+69*03:55#"), b"1");
    assert_eq!(st.ask1(b":MS#"), b"0");
    assert_eq!(st.ask(b":D#"), b"\x7f#");
    st.tell(b":Q#");
    assert_eq!(st.ask(b":D#"), b"#");
    // Stopped where it was: the position no longer moves (a goto of 65° in 60 s moves 0.3° in
    // the 300 ms below, a thousand seconds of RA).
    let before = read_position(&mut st, b"");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(read_position(&mut st, b""), before);
    assert_ne!(before, m81());
    let notes = run.journal.notes(1).join("\n");
    assert!(
        notes.contains("stop (:Q#): the goto under way abandoned"),
        "{notes}"
    );
}

#[test]
fn the_clock_is_set_from_the_floor_s_midnight() {
    // The floor, 2026-10-01T00:00:00Z, is Unix 1 790 812 800 s.
    assert!(!clock_unset(1_790_812_800.0));
    assert!(clock_unset(1_790_812_800.0 - 1e-6));
    // A clock stuck at the date of an image, 2026-01-01T00:00:00Z, is not set.
    assert!(clock_unset(1_767_225_600.0));
}
