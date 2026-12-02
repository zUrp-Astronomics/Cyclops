// SOURCE: cyclops — 4_Firmware/record/tests/memory.rs, the reader's memory on a large file
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! The reader's memory does not grow with the file. A file of 128 MiB — 128 frames of 1 MiB from
//! the camera, 640 states and 128 commands interleaved — is read to the end, and the peak of the
//! process's resident memory (`VmHWM`, reset through `/proc/self/clear_refs` just before) grows by
//! less than 4 MiB.
//!
//! The bound, from what the reader holds: one payload buffer per cursor, each grown to its
//! source's largest payload (1 MiB for the camera, a few hundred bytes for the others), an 8 KiB
//! read buffer per cursor and for the walk of `open` — about 1.05 MiB — with room for the
//! allocator and the pages of code first touched. A reader that held the file would grow by 128
//! MiB. Measured: `README.md`, « Tests ». This test is alone in its binary, so that no other test
//! shares the process's memory while it measures.

mod common;

use common::*;
use cyclops_record::{End, Reader, Writer};

const MIB: u64 = 1 << 20;

/// A field of `/proc/self/status`, in KiB.
fn status_kib(field: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with(field)).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[test]
fn reading_a_large_file_does_not_grow_memory_with_it() {
    let dir = scratch("memory");
    let path = dir.join("night.cyrec");
    let frames = 128u64;
    {
        let mut w = Writer::create(&path).unwrap();
        let mut rng = Rng::new(11);
        let mut frame = rng.bytes(MIB as usize);
        let state = rng.bytes(200);
        let ms = 1_000_000;
        for i in 0..frames {
            frame[..8].copy_from_slice(&i.to_le_bytes());
            for j in 0..5 {
                w.append(
                    "liaison",
                    "state",
                    (i * 100 + j * 20 + 30) * ms,
                    i * 5 + j,
                    &state,
                )
                .unwrap();
            }
            w.append("commands", "cmd", (i * 100 + 50) * ms, i, b":Mn#")
                .unwrap();
            // Written after the states it precedes: frames come late.
            w.append("camera", "frame", i * 100 * ms, i, &frame)
                .unwrap();
        }
        w.sync().unwrap();
    }
    let len = std::fs::metadata(&path).unwrap().len();
    assert!(len > 128 * MIB);

    std::fs::write("/proc/self/clear_refs", "5")
        .expect("resetting VmHWM through /proc/self/clear_refs");
    let rss_before = status_kib("VmRSS:");
    let hwm_before = status_kib("VmHWM:");

    let mut reader = Reader::open(&[&path]).unwrap();
    let (mut n, mut frames_seen, mut last_time) = (0u64, 0u64, 0u64);
    while let Some(r) = reader.next() {
        let r = r.unwrap();
        assert!(r.time_ns >= last_time);
        last_time = r.time_ns;
        if r.source.as_str() == "camera" {
            assert_eq!(r.payload.len() as u64, MIB);
            assert_eq!(r.payload[..8], frames_seen.to_le_bytes());
            frames_seen += 1;
        }
        n += 1;
    }
    assert_eq!(reader.ends(), [End::Complete]);
    assert_eq!((n, frames_seen), (frames * 7, frames));
    let hwm_after = status_kib("VmHWM:");
    let growth = hwm_after - hwm_before.min(rss_before);
    eprintln!(
        "memory: file {} MiB, {n} records; peak resident memory {} KiB before reading, {} KiB after: grew by {growth} KiB",
        len / MIB,
        hwm_before,
        hwm_after
    );
    assert!(
        growth < 4 * 1024,
        "reading a {} MiB file grew memory by {growth} KiB",
        len / MIB
    );
}
