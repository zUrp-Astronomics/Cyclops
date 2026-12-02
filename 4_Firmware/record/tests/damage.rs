// SOURCE: cyclops — 4_Firmware/record/tests/damage.rs, a file cut or altered at every byte
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A power cut and an altered byte, at every position of a small file of three sources.
//!
//! - **Cut** at every byte, 0 to its length: every record whole before the cut is read, in order;
//!   the torn record is reported (`End::Torn`, at its offset) and never read as a record; a cut
//!   exactly between two records is a complete file, since nothing tells it from one.
//! - **Altered** at every byte, by three masks: in the file header, the file is refused; in a
//!   record's header, the reading stops at that record (`End::Defect`), every record before it
//!   read; in a record's body, that record alone is reported (`ReadError::BodyChecksum`) at its
//!   place in the order, every other one read. A CRC-32C detects every burst of 32 bits or fewer,
//!   so no alteration of one byte may go unseen: the expected outcome is exact, not probable.

mod common;

use common::*;
use cyclops_record::{Defect, End, OpenError, Reader};

/// Three sources, written in an order that is not their time order (the camera's frames are
/// dated at their exposure, written later), with equal dates across sources and an empty
/// payload.
fn session() -> Vec<Rec> {
    vec![
        rec("liaison", "state", 100, 1, b"state 1"),
        rec("camera", "frame", 90, 1, &[0xAA; 20]),
        rec("commands", "cmd", 100, 1, b""),
        rec("liaison", "event", 150, 2, b"ev"),
        rec("camera", "frame", 190, 2, b""),
        rec("liaison", "state", 200, 3, b"state 3"),
        rec("commands", "cmd", 210, 7, b":Q#"),
        rec("camera", "frame", 290, 3, &[0x55; 9]),
        rec("liaison", "state", 290, 4, b"state 4"),
    ]
}

/// The records of `session()` whose index passes `keep`, in the merge order: date, source, number.
fn merged(recs: &[Rec], keep: impl Fn(usize) -> bool) -> Vec<(usize, Out)> {
    let mut v: Vec<(usize, &Rec)> = recs.iter().enumerate().filter(|(i, _)| keep(*i)).collect();
    v.sort_by(|a, b| (a.1.time, a.1.source, a.1.seq).cmp(&(b.1.time, b.1.source, b.1.seq)));
    v.into_iter().map(|(i, r)| (i, Out::from(r))).collect()
}

#[test]
fn the_merge_order_of_the_session_is_the_one_written_by_hand() {
    let order: Vec<usize> = merged(&session(), |_| true)
        .into_iter()
        .map(|(i, _)| i)
        .collect();
    assert_eq!(order, [1, 2, 0, 3, 4, 5, 6, 7, 8]);
    let dir = scratch("damage_order");
    let path = dir.join("whole.cyrec");
    write(&path, &session());
    let (ends, out) = read_all(&[&path]);
    assert_eq!(ends, [End::Complete]);
    assert_eq!(
        out,
        merged(&session(), |_| true)
            .into_iter()
            .map(|(_, o)| o)
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_file_cut_at_any_byte_gives_every_whole_record_and_reports_the_torn_one() {
    let recs = session();
    let dir = scratch("cut");
    let whole = dir.join("whole.cyrec");
    write(&whole, &recs);
    let bytes = std::fs::read(&whole).unwrap();
    let (starts, len) = offsets(&recs);
    assert_eq!(bytes.len() as u64, len);
    let cut = dir.join("cut.cyrec");
    for p in 0..=bytes.len() {
        std::fs::write(&cut, &bytes[..p]).unwrap();
        let (ends, out) = read_all(&[&cut]);
        let p = p as u64;
        let end_of = |i: usize| starts.get(i + 1).copied().unwrap_or(len);
        let expected_end = if p < 16 {
            End::Torn { offset: 0 }
        } else {
            match (0..recs.len()).find(|&i| end_of(i) > p) {
                Some(i) if starts[i] < p => End::Torn { offset: starts[i] },
                _ => End::Complete,
            }
        };
        assert_eq!(ends, [expected_end], "cut at {p}");
        let expected: Vec<Out> = merged(&recs, |i| p >= 16 && end_of(i) <= p)
            .into_iter()
            .map(|(_, o)| o)
            .collect();
        assert_eq!(out, expected, "cut at {p}");
    }
}

#[test]
fn an_altered_byte_anywhere_is_detected_and_reported() {
    let recs = session();
    let dir = scratch("alter");
    let whole = dir.join("whole.cyrec");
    write(&whole, &recs);
    let bytes = std::fs::read(&whole).unwrap();
    let (starts, _) = offsets(&recs);
    let altered = dir.join("altered.cyrec");
    for k in 0..bytes.len() {
        for mask in [0x01u8, 0x80, 0xFF] {
            let mut b = bytes.clone();
            b[k] ^= mask;
            std::fs::write(&altered, &b).unwrap();
            let k = k as u64;
            let what = format!("byte {k} ^ {mask:#04x}");
            if k < 16 {
                let e = Reader::open(&[&altered]).unwrap_err();
                if k < 8 {
                    assert!(
                        matches!(e, OpenError::NotARecordFile { file: 0 }),
                        "{what}: {e}"
                    );
                } else {
                    assert!(
                        matches!(e, OpenError::HeaderChecksum { file: 0 }),
                        "{what}: {e}"
                    );
                }
                continue;
            }
            let i = starts.iter().rposition(|&s| s <= k).unwrap();
            let (ends, out) = read_all(&[&altered]);
            if k < starts[i] + 64 {
                assert_eq!(
                    ends,
                    [End::Defect {
                        offset: starts[i],
                        defect: Defect::Checksum
                    }],
                    "{what}"
                );
                let expected: Vec<Out> = merged(&recs, |j| j < i)
                    .into_iter()
                    .map(|(_, o)| o)
                    .collect();
                assert_eq!(out, expected, "{what}");
            } else {
                assert_eq!(ends, [End::Complete], "{what}");
                let expected: Vec<Out> = merged(&recs, |_| true)
                    .into_iter()
                    .map(|(j, o)| {
                        if j == i {
                            let r = &recs[i];
                            Out::BodyChecksum {
                                file: 0,
                                offset: starts[i],
                                source: r.source.into(),
                                seq: r.seq,
                            }
                        } else {
                            o
                        }
                    })
                    .collect();
                assert_eq!(out, expected, "{what}");
            }
        }
    }
}
