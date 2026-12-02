// SOURCE: cyclops — 4_Firmware/record/tests/writer.rs, the writer: exact round trip, refusals
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The writer and the round trip: what is written is read back byte for byte, from 0 bytes to
//! several MB; the bytes are those of `README.md`'s table; the file only grows; a record that
//! goes back for its source is refused, with a typed error, and leaves the file as it was.

mod common;

use common::*;
use cyclops_record::format::{MAX_PAYLOAD, MAX_SOURCES};
use cyclops_record::{AppendError, End, NameError, Writer};

#[test]
fn round_trip_is_exact_from_zero_bytes_to_several_megabytes() {
    let dir = scratch("round_trip");
    let path = dir.join("session.cyrec");
    let mut rng = Rng::new(7);
    // Around the 8-byte steps of the CRC and the 8 KiB read buffer, an IMX296 frame (1456 × 1088
    // × 2 bytes) and an IMX477 one (4056 × 3040 × 2).
    let sizes = [
        0,
        1,
        7,
        8,
        9,
        63,
        64,
        65,
        8191,
        8192,
        8193,
        1456 * 1088 * 2,
        4056 * 3040 * 2,
    ];
    let recs: Vec<Rec> = sizes
        .iter()
        .enumerate()
        .map(|(i, &n)| Rec {
            source: "camera",
            kind: "frame",
            time: 1_000 * i as u64,
            seq: i as u64,
            payload: rng.bytes(n),
        })
        .collect();
    write(&path, &recs);
    let (ends, out) = read_all(&[&path]);
    assert_eq!(ends, [End::Complete]);
    assert_eq!(out, recs.iter().map(Out::from).collect::<Vec<_>>());
    assert_eq!(std::fs::metadata(&path).unwrap().len(), offsets(&recs).1);
}

#[test]
fn the_bytes_are_those_of_the_readme() {
    let dir = scratch("bytes");
    let path = dir.join("session.cyrec");
    write(
        &path,
        &[
            rec("liaison", "state", 0x0102_0304_0506_0708, 42, b"{\"x\":1}"),
            rec("camera", "frame", u64::MAX, u64::MAX, b""),
        ],
    );
    let mut expected = forge_file_header(1, 0);
    expected.extend(forge_record(
        b"liaison",
        b"state",
        0x0102_0304_0506_0708,
        42,
        b"",
        b"{\"x\":1}",
    ));
    expected.extend(forge_record(
        b"camera",
        b"frame",
        u64::MAX,
        u64::MAX,
        b"",
        b"",
    ));
    assert_eq!(std::fs::read(&path).unwrap(), expected);
}

#[test]
fn the_file_only_grows_each_state_a_prefix_of_the_next() {
    let dir = scratch("prefix");
    let path = dir.join("session.cyrec");
    let mut w = Writer::create(&path).unwrap();
    let mut before = std::fs::read(&path).unwrap();
    assert_eq!(before.len(), 16);
    let mut rng = Rng::new(3);
    for i in 0..20u64 {
        let source = ["camera", "liaison", "commands"][(i % 3) as usize];
        w.append(source, "k", i * 10, i, &rng.bytes((i * 37 % 300) as usize))
            .unwrap();
        let after = std::fs::read(&path).unwrap();
        assert!(after.len() > before.len());
        assert_eq!(
            after[..before.len()],
            before[..],
            "record {i} rewrote earlier bytes"
        );
        before = after;
    }
}

#[test]
fn create_refuses_an_existing_file_and_leaves_it_untouched() {
    let dir = scratch("create");
    let path = dir.join("session.cyrec");
    write(&path, &[rec("liaison", "state", 1, 1, b"kept")]);
    let bytes = std::fs::read(&path).unwrap();
    let err = Writer::create(&path).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn a_date_or_number_that_goes_back_is_refused_and_writes_nothing() {
    let dir = scratch("refusals");
    let path = dir.join("session.cyrec");
    let mut w = Writer::create(&path).unwrap();
    w.append("liaison", "state", 100, 5, b"a").unwrap();
    w.append("camera", "frame", 50, 1, b"b").unwrap(); // another source: its own order
    let len = std::fs::metadata(&path).unwrap().len();

    let e = w.append("liaison", "state", 99, 6, b"x").unwrap_err();
    assert!(
        matches!(
            e,
            AppendError::TimeBackwards {
                last: 100,
                got: 99,
                ..
            }
        ),
        "{e}"
    );
    assert_eq!(
        e.to_string(),
        "liaison: date 99 ns before the last one, 100 ns"
    );
    let e = w.append("liaison", "state", 100, 5, b"x").unwrap_err();
    assert!(
        matches!(
            e,
            AppendError::SeqNotAfter {
                last: 5,
                got: 5,
                ..
            }
        ),
        "{e}"
    );
    let e = w.append("liaison", "state", 200, 4, b"x").unwrap_err();
    assert!(
        matches!(
            e,
            AppendError::SeqNotAfter {
                last: 5,
                got: 4,
                ..
            }
        ),
        "{e}"
    );
    let e = w.append("camera", "frame", 49, 2, b"x").unwrap_err();
    assert!(
        matches!(
            e,
            AppendError::TimeBackwards {
                last: 50,
                got: 49,
                ..
            }
        ),
        "{e}"
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().len(),
        len,
        "a refusal wrote bytes"
    );

    // Equal dates are not a step back; the writer goes on after a refusal.
    w.append("liaison", "event", 100, 6, b"c").unwrap();
    w.sync().unwrap();
    let (ends, out) = read_all(&[&path]);
    assert_eq!(ends, [End::Complete]);
    assert_eq!(
        out,
        [
            Out::from(&rec("camera", "frame", 50, 1, b"b")),
            Out::from(&rec("liaison", "state", 100, 5, b"a")),
            Out::from(&rec("liaison", "event", 100, 6, b"c")),
        ]
    );
}

#[test]
fn names_payload_size_and_the_table_of_sources_are_bounded() {
    let dir = scratch("bounds");
    let path = dir.join("session.cyrec");
    let mut w = Writer::create(&path).unwrap();
    let len = std::fs::metadata(&path).unwrap().len();
    assert!(matches!(
        w.append("", "k", 0, 0, b""),
        Err(AppendError::Source(NameError::Empty))
    ));
    assert!(matches!(
        w.append("s", "a kind", 0, 0, b""),
        Err(AppendError::Kind(NameError::Byte { byte: b' ' }))
    ));
    assert!(matches!(
        w.append("seventeen-bytes!!", "k", 0, 0, b""),
        Err(AppendError::Source(NameError::TooLong { len: 17 }))
    ));
    let big = vec![0u8; MAX_PAYLOAD as usize + 1];
    assert!(matches!(
        w.append("s", "k", 0, 0, &big),
        Err(AppendError::PayloadTooLarge { len }) if len == MAX_PAYLOAD as usize + 1
    ));
    assert_eq!(std::fs::metadata(&path).unwrap().len(), len);

    let names: Vec<String> = (0..=MAX_SOURCES).map(|i| format!("s{i}")).collect();
    for name in &names[..MAX_SOURCES] {
        w.append(name, "k", 0, 0, b"").unwrap();
    }
    assert!(matches!(
        w.append(&names[MAX_SOURCES], "k", 0, 0, b""),
        Err(AppendError::TooManySources)
    ));
    w.append(&names[0], "k", 0, 1, b"").unwrap(); // a known source still writes
}
