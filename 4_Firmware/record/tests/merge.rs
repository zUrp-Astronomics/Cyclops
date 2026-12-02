// SOURCE: cyclops — 4_Firmware/record/tests/merge.rs, the merge, the replay, the versions
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The reader: three interleaved sources merged in an order written by hand, whether they come
//! from one file or three; the tie-break (date, source, number, place of the file in the list);
//! the replay under a virtual clock, the same twice bit for bit; the versions (an unknown major
//! refused, a later minor read); and the files only a foreign writer makes (a record that goes
//! back for its source, a field outside the format, too many sources), stopped where they break.

mod common;

use common::*;
use cyclops_record::format::MAX_SOURCES;
use cyclops_record::{Defect, End, OpenError, Reader};

/// Three sources: the camera at 10 Hz from 0 ms, the liaison at 5 Hz from 30 ms, the commands
/// at 25, 100 and 400 ms — dates in ns.
fn sources() -> [Vec<Rec>; 3] {
    let ms = 1_000_000u64;
    let camera = (0..5)
        .map(|i| rec("camera", "frame", i * 100 * ms, i + 1, &[i as u8; 3]))
        .collect();
    let liaison = (0..3)
        .map(|i| rec("liaison", "state", 30 * ms + i * 200 * ms, 10 + i, b"s"))
        .collect();
    let commands = vec![
        rec("commands", "cmd", 25 * ms, 1, b":Sr"),
        rec("commands", "cmd", 100 * ms, 2, b":MS"), // the same date as camera 2
        rec("commands", "cmd", 400 * ms, 3, b":Q"),  // the same date as camera 5
    ];
    [camera, liaison, commands]
}

/// The merge order, written by hand: (source, number).
const ORDER: [(&str, u64); 11] = [
    ("camera", 1),   //   0 ms
    ("commands", 1), //  25 ms
    ("liaison", 10), //  30 ms
    ("camera", 2),   // 100 ms, "camera" < "commands"
    ("commands", 2), // 100 ms
    ("camera", 3),   // 200 ms
    ("liaison", 11), // 230 ms
    ("camera", 4),   // 300 ms
    ("camera", 5),   // 400 ms
    ("commands", 3), // 400 ms
    ("liaison", 12), // 430 ms
];

fn order_of(out: &[Out]) -> Vec<(String, u64)> {
    out.iter()
        .map(|o| match o {
            Out::Rec { source, seq, .. } => (source.clone(), *seq),
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

fn expected_order() -> Vec<(String, u64)> {
    ORDER.iter().map(|(s, n)| (s.to_string(), *n)).collect()
}

#[test]
fn three_interleaved_sources_in_one_file_merge_in_the_known_order() {
    let dir = scratch("merge_one");
    let path = dir.join("session.cyrec");
    let [camera, liaison, commands] = sources();
    // Written source by source: the file's order is far from the time order.
    let all: Vec<Rec> = liaison.into_iter().chain(commands).chain(camera).collect();
    write(&path, &all);
    let (ends, out) = read_all(&[&path]);
    assert_eq!(ends, [End::Complete]);
    assert_eq!(order_of(&out), expected_order());
}

#[test]
fn three_sources_in_three_files_merge_in_the_same_order_whatever_the_list() {
    let dir = scratch("merge_three");
    let [camera, liaison, commands] = sources();
    let paths = [
        dir.join("camera.cyrec"),
        dir.join("liaison.cyrec"),
        dir.join("commands.cyrec"),
    ];
    write(&paths[0], &camera);
    write(&paths[1], &liaison);
    write(&paths[2], &commands);
    let (ends, out) = read_all(&paths);
    assert_eq!(ends, [End::Complete; 3]);
    assert_eq!(order_of(&out), expected_order());
    let reversed = [&paths[2], &paths[1], &paths[0]];
    assert_eq!(read_all(&reversed).1, out);
}

#[test]
fn the_same_source_and_number_in_two_files_follow_the_list() {
    let dir = scratch("merge_tie");
    let a = dir.join("a.cyrec");
    let b = dir.join("b.cyrec");
    write(&a, &[rec("liaison", "state", 10, 1, b"from a")]);
    write(&b, &[rec("liaison", "state", 10, 1, b"from b")]);
    let payloads = |out: Vec<Out>| -> Vec<Vec<u8>> {
        out.into_iter()
            .map(|o| match o {
                Out::Rec { payload, .. } => payload,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(
        payloads(read_all(&[&a, &b]).1),
        [b"from a".to_vec(), b"from b".to_vec()]
    );
    assert_eq!(
        payloads(read_all(&[&b, &a]).1),
        [b"from b".to_vec(), b"from a".to_vec()]
    );
}

/// A replay as a caller writes it: a virtual clock stepped by `step` ns from 0 to past the last
/// date, every record handed out with the clock at which it came.
fn replay(paths: &[std::path::PathBuf], step: u64) -> Vec<(u64, Out)> {
    let mut reader = Reader::open(paths).unwrap();
    let mut got = Vec::new();
    let last = 1_000_000_000u64; // after the last record of `sources()`
    let mut t = 0u64;
    while t <= last {
        while let Some(r) = reader.next_until(t) {
            got.push((t, owned(r)));
        }
        t += step;
    }
    assert!(reader.next().is_none(), "records left after the last date");
    got
}

#[test]
fn the_replay_hands_out_everything_dated_up_to_t_in_order_and_twice_the_same() {
    let dir = scratch("replay");
    let [camera, liaison, commands] = sources();
    let paths = vec![
        dir.join("camera.cyrec"),
        dir.join("liaison.cyrec"),
        dir.join("commands.cyrec"),
    ];
    write(&paths[0], &camera);
    write(&paths[1], &liaison);
    write(&paths[2], &commands);

    let step = 50_000_000; // 50 ms
    let first = replay(&paths, step);
    let second = replay(&paths, step);
    assert_eq!(first, second, "two replays differ");

    // Each record comes at the first tick of the clock at or after its date, in the merge order.
    let (_, all) = read_all(&paths);
    assert_eq!(
        first.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>(),
        all
    );
    for (t, o) in &first {
        let Out::Rec { time, .. } = o else {
            panic!("{o:?}")
        };
        assert!(
            *time <= *t && *t < *time + step,
            "record at {time} came at {t}"
        );
    }

    // A clock that is not advanced hands out nothing more; one that goes back neither.
    let mut reader = Reader::open(&paths).unwrap();
    let mut n = 0;
    while reader.next_until(100_000_000).is_some() {
        n += 1;
    }
    assert_eq!(n, 5); // camera 1, commands 1, liaison 10, camera 2, commands 2
    assert!(reader.next_until(100_000_000).is_none());
    assert!(reader.next_until(0).is_none());
    let next = owned(reader.next_until(200_000_000).unwrap());
    assert!(
        matches!(next, Out::Rec { ref source, seq: 3, .. } if source == "camera"),
        "{next:?}"
    );
}

#[test]
fn an_unknown_major_is_refused() {
    let dir = scratch("major");
    for (major, minor) in [(0u16, 0u16), (2, 0), (u16::MAX, 3)] {
        let path = dir.join(format!("v{major}.cyrec"));
        let mut b = forge_file_header(major, minor);
        b.extend(forge_record(b"liaison", b"state", 1, 1, b"", b"x"));
        std::fs::write(&path, b).unwrap();
        let e = Reader::open(&[&path]).unwrap_err();
        assert!(
            matches!(e, OpenError::UnknownMajor { file: 0, major: m, minor: n } if m == major && n == minor),
            "{e}"
        );
    }
}

#[test]
fn a_later_minor_is_read_its_extensions_skipped() {
    let dir = scratch("minor");
    let path = dir.join("v1.5.cyrec");
    let mut b = forge_file_header(1, 5);
    b.extend(forge_record(
        b"camera",
        b"frame",
        10,
        1,
        b"a field of 1.5",
        b"payload one",
    ));
    b.extend(forge_record(
        b"camera",
        b"frame",
        20,
        2,
        b"",
        b"payload two",
    ));
    b.extend(forge_record(b"liaison", b"state", 15, 1, &[7u8; 300], b""));
    std::fs::write(&path, b).unwrap();
    let (ends, out) = read_all(&[&path]);
    assert_eq!(ends, [End::Complete]);
    assert_eq!(
        out,
        [
            Out::from(&rec("camera", "frame", 10, 1, b"payload one")),
            Out::from(&rec("liaison", "state", 15, 1, b"")),
            Out::from(&rec("camera", "frame", 20, 2, b"payload two")),
        ]
    );
}

/// A file forged from records, and the offset of each.
fn forged(dir: &std::path::Path, name: &str, recs: &[Vec<u8>]) -> (std::path::PathBuf, Vec<u64>) {
    let path = dir.join(name);
    let mut b = forge_file_header(1, 0);
    let mut at = Vec::new();
    for r in recs {
        at.push(b.len() as u64);
        b.extend_from_slice(r);
    }
    std::fs::write(&path, b).unwrap();
    (path, at)
}

#[test]
fn a_foreign_file_that_breaks_the_order_or_the_format_stops_there() {
    let dir = scratch("foreign");
    let ok = forge_record(b"liaison", b"state", 10, 5, b"", b"ok");
    let cases: [(&str, Vec<u8>, Defect); 5] = [
        (
            "time_back",
            forge_record(b"liaison", b"state", 9, 6, b"", b""),
            Defect::TimeBackwards,
        ),
        (
            "seq_same",
            forge_record(b"liaison", b"state", 10, 5, b"", b""),
            Defect::SeqNotAfter,
        ),
        (
            "seq_back",
            forge_record(b"liaison", b"state", 11, 4, b"", b""),
            Defect::SeqNotAfter,
        ),
        (
            "bad_name",
            forge_record(b"lia son", b"state", 11, 6, b"", b""),
            Defect::Field,
        ),
        (
            "bad_kind",
            forge_record(b"liaison", b"", 11, 6, b"", b""),
            Defect::Field,
        ),
    ];
    for (name, bad, defect) in cases {
        let after = forge_record(b"camera", b"frame", 1, 1, b"", b"lost");
        let (path, at) = forged(&dir, name, &[ok.clone(), bad, after]);
        let (ends, out) = read_all(&[&path]);
        assert_eq!(
            ends,
            [End::Defect {
                offset: at[1],
                defect
            }],
            "{name}"
        );
        assert_eq!(
            out,
            [Out::from(&rec("liaison", "state", 10, 5, b"ok"))],
            "{name}"
        );
    }

    let names: Vec<String> = (0..=MAX_SOURCES).map(|i| format!("s{i:02}")).collect();
    let recs: Vec<Vec<u8>> = names
        .iter()
        .map(|n| forge_record(n.as_bytes(), b"k", 1, 1, b"", b""))
        .collect();
    let (path, at) = forged(&dir, "too_many", &recs);
    let (ends, out) = read_all(&[&path]);
    assert_eq!(
        ends,
        [End::Defect {
            offset: at[MAX_SOURCES],
            defect: Defect::TooManySources
        }]
    );
    assert_eq!(out.len(), MAX_SOURCES);
}

#[test]
fn a_file_with_no_record_and_no_file_at_all() {
    let dir = scratch("empty");
    let path = dir.join("empty.cyrec");
    write(&path, &[]);
    assert_eq!(read_all(&[&path]), (vec![End::Complete], vec![]));
    let none: [&std::path::Path; 0] = [];
    assert_eq!(read_all(&none), (vec![], vec![]));
    let missing = dir.join("missing.cyrec");
    let e = Reader::open(&[&path, &missing]).unwrap_err();
    assert!(matches!(e, OpenError::Io { file: 1, .. }), "{e}");
    std::fs::write(dir.join("text"), b"not a record\n").unwrap();
    let e = Reader::open(&[dir.join("text")]).unwrap_err();
    assert!(matches!(e, OpenError::NotARecordFile { file: 0 }), "{e}");
}
