// SOURCE: cyclops — 4_Firmware/fake-mount/tests/sieve.rs, what a frame of Cyclops changed by one byte becomes, on the firmware
// AUTHOR: engineer
// DATE: 2026-10-18 (the reads of the loop left to their operation: 2026-10-23, #202)
// STATUS: active
//
// The sieve of residue R15 (study E12, § 6.3; #189): the board dispatches on the first letters of
// a frame (`Command.cpp:93-113`, then `command[1]`, then `command[2..]` for `:GX…` and `:SX…`), so a
// letter changed on the line can make another command of a frame of Cyclops. Every byte of the
// command part of each frame of Cyclops's closed set considered here is changed to every other
// value, one byte at a time, and the board is compared before and after:
// - the domain: the fourteen reads of the closed set that the liaison sends (contract § 3), each
//   byte between the `:` and the `#` — those of the commissioning among them, `:GVb#`, `:GVB#` and
//   `:GXCS#` (contract § 3.1, #363, #370); the other reads of § 3.1 (#202) enter the sieve with
//   the operation that sends them; the write frames of Cyclops, today and
//   for point 3 — `:SXRr,…#`, `:SXRd,…#` (K4),
//   `:SrL…#`, `:SdL…#`, `:CM#`, `:MS#` (contract §§ 4.5 to 4.10) — each byte before the first digit
//   or comma. The values `:`, `#` and 0x06 are left to S09 (degradation § 5): frame effects, not
//   commands;
// - what is compared: the reply, the EEPROM, the state read back by `:GXAS#` and the other reads
//   of the closed set, the axes' steps (`:GXDP0#`, `:GXDP1#`, sent here on the USB port as in
//   `rate_offset.rs`), the hand-controller line (a `:GVP#` on it), and the board's own reboots;
// - the classes, the first that applies, in this order (the human's arbitration, 2026-10-18):
//   1 movement, 2 EEPROM write, 3 action on the state, 4 read without effect, 5 refused.
// README.md, « What a frame of Cyclops changed by one byte becomes », lists every variant of
// classes 1 to 3 and counts the others: this test fails if the README and the sieve disagree.
//
// **How each variant starts from the known state.** A board in the known state (alt-az, past the
// grace of power-on, synced and tracking) takes the variants one after the other, each in a slot of
// fixed duration; a control board, built by the same calls, runs the same slots without the
// variant. The firmware being deterministic, a variant without an effect leaves the two boards
// reading the same bytes, slot after slot. A variant that shows a difference is played again
// alone, in the first slot of a freshly built board, which gives its class; then the board is
// rebuilt. A variant that showed a difference in the run but not alone would mean an earlier one
// had an effect seen late: the test fails then, rather than misclassify.
//
// With `CYCLOPS_SIEVE_BLESS=1`, the test writes what it observed into README.md instead of
// comparing: for a firmware or a domain that changed on purpose.

mod common;

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use cyclops_fake_mount::{Board, Link, Port};

// --- The domain ----------------------------------------------------------------------------------

/// The fourteen reads of the closed set that the liaison sends (contract § 3): the liaison's
/// `Frame::ALL`, those of the commissioning last.
const READS: [&str; 14] = [
    ":GVP#", ":GVN#", ":GXAS#", ":Gtf#", ":Ggf#", ":GXrg#", ":GXrt#", ":GXEO#", ":GXAn#", ":GXAr#",
    ":GXAf#", ":GVb#", ":GVB#", ":GXCS#",
];

/// The values left to S09: the frame's start and end, and the acknowledgement.
const LEFT_TO_S09: [u8; 3] = [b':', b'#', 0x06];

/// A frame of Cyclops: how the README names it, and its bytes.
struct Origin {
    label: &'static str,
    frame: Vec<u8>,
}

/// `:SXRr,<hex16>#` or `:SXRd,<hex16>#` in Cyclops's canonical form (contract § 4.9), for `v`.
fn sxr(axis: char, v: f64) -> Vec<u8> {
    let bits = f64::from_bits(v.to_bits() | 0xff);
    let hex: String = bits
        .to_le_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!(":SXR{axis},{hex}#").into_bytes()
}

/// The values the write frames carry; only their command part is changed.
const RATE: f64 = 0.5;
const RA: f64 = 123.456_789_012;
const DEC: f64 = 30.0;

fn origins() -> Vec<Origin> {
    let mut all: Vec<Origin> = READS
        .iter()
        .map(|r| Origin {
            label: r,
            frame: r.as_bytes().to_vec(),
        })
        .collect();
    all.push(Origin {
        label: ":SXRr,<hex16>#",
        frame: sxr('r', RATE),
    });
    all.push(Origin {
        label: ":SXRd,<hex16>#",
        frame: sxr('d', RATE),
    });
    all.push(Origin {
        label: ":SrL<ra>#",
        frame: srl(RA),
    });
    all.push(Origin {
        label: ":SdL<dec>#",
        frame: sdl(DEC),
    });
    all.push(Origin {
        label: ":CM#",
        frame: b":CM#".to_vec(),
    });
    all.push(Origin {
        label: ":MS#",
        frame: b":MS#".to_vec(),
    });
    all
}

/// The positions of the command part: between the `:` and the first digit, comma or `#`.
fn command_part(frame: &[u8]) -> std::ops::Range<usize> {
    let end = frame
        .iter()
        .position(|b| b.is_ascii_digit() || *b == b',' || *b == b'#')
        .expect("a frame ends with #");
    1..end
}

#[derive(Clone)]
struct Variant {
    origin: usize,
    position: usize,
    value: u8,
    frame: Vec<u8>,
}

fn domain(origins: &[Origin]) -> Vec<Variant> {
    let mut all = Vec::new();
    for (o, origin) in origins.iter().enumerate() {
        for position in command_part(&origin.frame) {
            for value in 0..=255u8 {
                if value == origin.frame[position] || LEFT_TO_S09.contains(&value) {
                    continue;
                }
                let mut frame = origin.frame.clone();
                frame[position] = value;
                all.push(Variant {
                    origin: o,
                    position,
                    value,
                    frame,
                });
            }
        }
    }
    all
}

// --- A slot: a variant, then what the board shows -----------------------------------------------

/// The reads of a slot's observation, after `:GXAS#` at its first instant: the closed set, then
/// the axes' steps.
fn observed_reads() -> Vec<&'static str> {
    let mut all = READS.to_vec();
    all.push(":GXDP0#");
    all.push(":GXDP1#");
    all
}
const GXAS: usize = 2;

/// What a slot shows.
#[derive(Clone, PartialEq)]
struct Obs {
    /// What came back on the hand-controller line after the variant, up to the first read.
    reply: Vec<u8>,
    /// `:GXAS#` 250 ms after the variant.
    first: Vec<u8>,
    /// The reads of [`observed_reads`], from 450 ms after the variant.
    reads: Vec<Vec<u8>>,
    /// `:GVP#` on the hand-controller line, at the end.
    shc: Vec<u8>,
    eeprom: Vec<u8>,
    reboots: u32,
    on: bool,
}

/// A board in the known state, and its two ends.
struct Bench {
    board: Board,
    shc: Link,
    usb: Link,
}

/// The known state: an alt-az board at latitude 45°, past the 10 s of grace that follow
/// power-on, synced Cyclops's way at hour angle 1 h west and declination 30°, tracking, nothing
/// moving but the tracking; then another client poses its own target T0, 2 h east at
/// declination 50°, as in the sync that preserves it (contract § 6.2). The target is not the
/// position: a sync or a goto on the target, whenever it comes, is a change.
fn known_state() -> Bench {
    let board = altaz_board();
    board.advance(Duration::from_secs(15)).unwrap();
    let mut shc = board.link(Port::Shc);
    let mut usb = board.link(Port::Usb);
    let lst = gxas(&mut shc).lst_hours();
    assert_eq!(sync_at(&mut shc, lst, 1.0, 30.0).unwrap(), b"N/A#");
    let t0_ra = ((lst + 2.0) * 15.0).rem_euclid(360.0);
    assert_eq!(usb.exchange(&srl(t0_ra), QUIET).unwrap(), b"1");
    assert_eq!(usb.exchange(&sdl(50.0), QUIET).unwrap(), b"1");
    let g = gxas(&mut shc);
    assert!(g.tracking() && !g.slewing() && g.error() == 0 && g.guiding_state() == 0);
    assert!((g.target_dec_deg() - 50.0).abs() < 1e-9);
    Bench { board, shc, usb }
}

/// Writes `frame` on `link`, lets `wait` pass, and takes what came back: every slot takes the
/// same time, whatever the reply, so that two boards stay on the same instants.
fn read(link: &mut Link, frame: &[u8], wait: Duration) -> Vec<u8> {
    link.write_all(frame).unwrap();
    link.sleep(wait).unwrap();
    link.read_now()
}

const USB_READ: Duration = Duration::from_millis(1);
/// `:GVP#` and `TeenAstro#` on the 57 600-baud line: 15 bytes, 2.6 ms.
const SHC_READ: Duration = Duration::from_millis(5);

fn slot(bench: &mut Bench, variant: Option<&[u8]>) -> Obs {
    if let Some(frame) = variant {
        bench.shc.write_all(frame).unwrap();
    }
    // Long enough for a reply (137 bytes take 24 ms on the line), the start of a goto, and a
    // spiral's first move (200 ms after its start, MountQueriesTracking.cpp:522).
    bench.board.advance(Duration::from_millis(250)).unwrap();
    let reply = bench.shc.read_now();
    let first = read(&mut bench.usb, b":GXAS#", USB_READ);
    // Long enough to see the axes move faster than tracking can.
    bench.board.advance(Duration::from_millis(200)).unwrap();
    let reads = observed_reads()
        .iter()
        .map(|r| read(&mut bench.usb, r.as_bytes(), USB_READ))
        .collect();
    let shc = read(&mut bench.shc, b":GVP#", SHC_READ);
    Obs {
        reply,
        first,
        reads,
        shc,
        eeprom: bench.board.eeprom().unwrap(),
        reboots: bench.board.reboots(),
        on: bench.board.is_on(),
    }
}

/// The control: a board in the known state that runs the slots without a variant; its slot `k`
/// is what any board in the known state shows in its slot `k` after variants without effect.
struct Control {
    bench: Bench,
    slots: Vec<Arc<Obs>>,
}

fn control_slot(control: &Mutex<Control>, k: usize) -> Arc<Obs> {
    let mut control = control.lock().unwrap_or_else(|p| p.into_inner());
    while control.slots.len() <= k {
        let obs = slot(&mut control.bench, None);
        control.slots.push(Arc::new(obs));
    }
    Arc::clone(&control.slots[k])
}

// --- The classes ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Movement = 1,
    Eeprom = 2,
    State = 3,
    Read = 4,
    Refused = 5,
}

/// The `:GXAS#` fields that differ between two packets (contract § 5.3).
fn gxas_fields(a: &Gxas, b: &Gxas) -> Vec<&'static str> {
    let bits = |byte: usize, mask: u8| a.raw[byte] & mask != b.raw[byte] & mask;
    let bytes = |r: std::ops::Range<usize>| a.raw[r.clone()] != b.raw[r];
    let fields: [(&str, bool); 37] = [
        ("tracking", bits(0, 0x01)),
        ("goto", bits(0, 0x02)),
        ("tracking mode", bits(0, 0x0c)),
        ("park", bits(0, 0x30)),
        ("at home", bits(0, 0x40)),
        ("pier side", bits(0, 0x80)),
        ("guide rate", bits(1, 0x07)),
        ("aligned", bits(1, 0x08)),
        ("mount type", bits(1, 0x70)),
        ("spiral", bits(1, 0x80)),
        ("guiding axes", bits(2, 0x0f)),
        ("tracking compensation", bits(2, 0x30)),
        ("motor fault", bits(2, 0x40)),
        ("pulse guiding", bits(2, 0x80)),
        ("GNSS", bits(3, 0x1f)),
        ("guiding state", bits(3, 0xe0)),
        ("error", bytes(4..5)),
        ("encoders", bits(5, 0x03)),
        ("push-to", bits(5, 0x04)),
        ("motors", bits(5, 0x08)),
        ("focuser", bits(5, 0x10) || bytes(92..98)),
        ("UTC", bytes(6..12)),
        ("RA", bytes(12..20)),
        ("Dec", bytes(20..28)),
        ("alt", bytes(28..36)),
        ("az", bytes(36..44)),
        ("LST", bytes(44..52)),
        ("target RA", bytes(52..60)),
        ("target Dec", bytes(60..68)),
        ("ρ", bytes(68..76)),
        ("δ", bytes(76..84)),
        ("stored rates", bytes(84..92)),
        ("UTC offset", bytes(98..99)),
        ("alignment references", bytes(99..100)),
        ("alignment phase", bits(100, 0x03)),
        ("alignment star", bits(100, 0x1c)),
        ("goto state", bits(100, 0xe0)),
    ];
    fields
        .iter()
        .filter(|(_, differs)| *differs)
        .map(|(name, _)| *name)
        .collect()
}

/// The angle between two pointings given in altitude and azimuth, in arc seconds.
fn apart_arcsec(a: &Gxas, b: &Gxas) -> f64 {
    let (alt1, az1) = (a.alt_deg().to_radians(), a.az_deg().to_radians());
    let (alt2, az2) = (b.alt_deg().to_radians(), b.az_deg().to_radians());
    let c = alt1.sin() * alt2.sin() + alt1.cos() * alt2.cos() * (az1 - az2).cos();
    c.clamp(-1.0, 1.0).acos().to_degrees() * 3600.0
}

/// What moves, if anything does: a goto or a park under way, a guiding state, guided axes, or the
/// pointing moving across the sky, in the 200 ms between the two `:GXAS#`, faster than tracking
/// moves it on the control (at most 15″/s; 10″ in 200 ms is 50″/s).
fn movement(seen: &Obs, control: &Obs) -> Vec<String> {
    let (Ok(a1), Ok(a2)) = (Gxas::parse(&seen.first), Gxas::parse(&seen.reads[GXAS])) else {
        return Vec::new();
    };
    let mut what = Vec::new();
    if a1.slewing() || a2.slewing() || a1.goto_state() != 0 || a2.goto_state() != 0 {
        what.push("goto".to_string());
    }
    if a1.park() == 1 || a2.park() == 1 {
        what.push("parking".to_string());
    }
    let guiding = a2.guiding_state().max(a1.guiding_state());
    if guiding != 0 {
        what.push(format!("guiding state {guiding}"));
    } else if (a1.raw[2] | a2.raw[2]) & 0x8f != 0 {
        what.push("guided axes".to_string());
    }
    if let (Ok(c1), Ok(c2)) = (
        Gxas::parse(&control.first),
        Gxas::parse(&control.reads[GXAS]),
    ) {
        let moved = apart_arcsec(&a1, &a2) - apart_arcsec(&c1, &c2);
        if what.is_empty() && moved.abs() > 10.0 {
            what.push(format!(
                "axes moving ({:.0}″ in 200 ms)",
                apart_arcsec(&a1, &a2)
            ));
        }
    }
    what
}

/// The EEPROM bytes that differ, as ranges.
fn eeprom_ranges(a: &[u8], b: &[u8]) -> Vec<String> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for i in (0..a.len()).filter(|&i| a[i] != b[i]) {
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 == i => *end = i,
            _ => ranges.push((i, i)),
        }
    }
    ranges
        .iter()
        .map(|&(s, e)| {
            if s == e {
                format!("{s}")
            } else {
                format!("{s}-{e}")
            }
        })
        .collect()
}

/// The `:GXAS#` fields that [`movement`] already names.
const MOVEMENT_FIELDS: [&str; 6] = [
    "goto",
    "goto state",
    "park",
    "guiding axes",
    "pulse guiding",
    "guiding state",
];

/// What of the state differs, `:GXAS#` field by field (but those in `skip`), then the other reads,
/// the steps, the line.
fn state_changes(seen: &Obs, control: &Obs, skip: &[&str]) -> Vec<String> {
    if seen.reboots != control.reboots {
        return vec!["the board reboots".to_string()];
    }
    if seen.on != control.on {
        return vec!["the board off".to_string()];
    }
    let mut what: Vec<String> = Vec::new();
    let reads = observed_reads();
    let mut gxas_names: Vec<&str> = Vec::new();
    for (packet, reference) in [
        (&seen.first, &control.first),
        (&seen.reads[GXAS], &control.reads[GXAS]),
    ] {
        if packet == reference {
            continue;
        }
        match (Gxas::parse(packet), Gxas::parse(reference)) {
            (Ok(a), Ok(b)) => {
                for name in gxas_fields(&a, &b) {
                    if !gxas_names.contains(&name) && !skip.contains(&name) {
                        gxas_names.push(name);
                    }
                }
            }
            _ => what.push("`:GXAS#` unanswered or unreadable".to_string()),
        }
    }
    if !gxas_names.is_empty() {
        what.push(gxas_names.join(", "));
    }
    for (i, frame) in reads.iter().enumerate() {
        if i == GXAS || seen.reads[i] == control.reads[i] {
            continue;
        }
        if frame.starts_with(":GXDP") {
            if !what.iter().any(|w| w == "axis steps") {
                what.push("axis steps".to_string());
            }
        } else {
            what.push(format!("`{frame}`"));
        }
    }
    if seen.shc != control.shc {
        what.push("the hand-controller line".to_string());
    }
    what
}

/// Whether a reply is a refusal: nothing, or `0`, `0#`, `#`, padded or not.
fn refusal(reply: &[u8]) -> bool {
    let trimmed: Vec<u8> = reply.iter().copied().skip_while(|b| *b == b' ').collect();
    matches!(trimmed.as_slice(), b"" | b"0" | b"0#" | b"#")
}

/// The class of what a slot showed, against the control's same slot, and the effect observed.
fn classify(seen: &Obs, control: &Obs) -> (Class, String) {
    let moving = movement(seen, control);
    let eeprom = eeprom_ranges(&seen.eeprom, &control.eeprom);
    let skip: &[&str] = if moving.is_empty() {
        &[]
    } else {
        &MOVEMENT_FIELDS
    };
    let state = state_changes(seen, control, skip);
    let mut effect: Vec<String> = Vec::new();
    effect.extend(moving.iter().cloned());
    if !eeprom.is_empty() {
        effect.push(format!("EEPROM {}", eeprom.join(", ")));
    }
    effect.extend(state.iter().cloned());
    let class = if !moving.is_empty() {
        Class::Movement
    } else if !eeprom.is_empty() {
        Class::Eeprom
    } else if !state.is_empty() {
        Class::State
    } else if refusal(&seen.reply) {
        Class::Refused
    } else {
        Class::Read
    };
    (class, effect.join("; "))
}

/// Whether a slot shows anything else than its control, the reply aside.
fn differs(seen: &Obs, control: &Obs) -> bool {
    Obs {
        reply: Vec::new(),
        ..seen.clone()
    } != Obs {
        reply: Vec::new(),
        ..control.clone()
    }
}

// --- The run -------------------------------------------------------------------------------------

struct Outcome {
    class: Class,
    effect: String,
}

/// Runs the variants `chunk` of `all`, from a board freshly built in the known state, its slots
/// one after the other; rebuilds it after a variant that shows a difference. Each chunk starts on
/// its own board: which slot a variant takes depends on the domain only, not on the threads.
fn run_chunk(
    all: &[Variant],
    chunk: std::ops::Range<usize>,
    control: &Mutex<Control>,
    out: &mut BTreeMap<usize, Outcome>,
) {
    let mut bench: Option<(Bench, usize)> = None;
    for i in chunk {
        let variant = &all[i];
        let (b, k) = bench.get_or_insert_with(|| (known_state(), 0));
        let seen = slot(b, Some(&variant.frame));
        let reference = control_slot(control, *k);
        *k += 1;
        if !differs(&seen, &reference) {
            let class = if refusal(&seen.reply) {
                Class::Refused
            } else {
                Class::Read
            };
            out.insert(
                i,
                Outcome {
                    class,
                    effect: String::new(),
                },
            );
            continue;
        }
        // A difference: its class is that of the variant alone, on a fresh board.
        let at_first = *k == 1;
        let (seen, reference) = if at_first {
            (seen, reference)
        } else {
            let mut fresh = known_state();
            (
                slot(&mut fresh, Some(&variant.frame)),
                control_slot(control, 0),
            )
        };
        assert!(
            differs(&seen, &reference),
            "{:?} (position {} of a frame of Cyclops) showed a difference after other variants, \
             none alone: an earlier variant had an effect seen late",
            String::from_utf8_lossy(&variant.frame),
            variant.position,
        );
        let (class, effect) = classify(&seen, &reference);
        out.insert(i, Outcome { class, effect });
        bench = None;
    }
}

/// The letters the firmware dispatches on, as the board receives them: two after the `:`, four
/// for `:GX…` and `:SX…`; the parser drops spaces, CR and LF, and a NUL ends the command.
fn command_reached(frame: &[u8]) -> String {
    let received: Vec<u8> = frame[1..frame.len() - 1]
        .iter()
        .copied()
        .filter(|b| !b" \r\n".contains(b))
        .take_while(|b| *b != 0)
        .collect();
    let n = if received.starts_with(b"GX") || received.starts_with(b"SX") {
        4
    } else {
        2
    };
    let shown: String = received
        .iter()
        .take(n)
        .map(|&b| {
            if (0x21..0x7f).contains(&b) && b != b'`' && b != b'|' {
                (b as char).to_string()
            } else {
                format!("\\x{b:02x}")
            }
        })
        .collect();
    format!("`:{shown}`")
}

fn value_shown(v: u8) -> String {
    if (0x21..0x7f).contains(&v) && v != b'`' && v != b'|' {
        format!("0x{v:02x} `{}`", v as char)
    } else {
        format!("0x{v:02x}")
    }
}

/// The README's block: the counts per frame, then every variant of classes 1 to 3.
fn block(origins: &[Origin], all: &[Variant], out: &BTreeMap<usize, Outcome>) -> String {
    let mut s = String::new();
    s.push_str("<!-- sieve:begin (written by tests/sieve.rs with CYCLOPS_SIEVE_BLESS=1; the test holds it) -->\n");
    s.push_str(
        "| Frame | Positions | Variants | 1 movement | 2 EEPROM | 3 state | 4 read | 5 refused |\n",
    );
    s.push_str("|---|---|---|---|---|---|---|---|\n");
    let mut totals = [0usize; 6];
    for (o, origin) in origins.iter().enumerate() {
        let part = command_part(&origin.frame);
        let mut counts = [0usize; 6];
        for (i, v) in all.iter().enumerate() {
            if v.origin == o {
                counts[0] += 1;
                counts[out[&i].class as usize] += 1;
            }
        }
        for c in 0..6 {
            totals[c] += counts[c];
        }
        s.push_str(&format!(
            "| `{}` | {}-{} | {} | {} | {} | {} | {} | {} |\n",
            origin.label,
            part.start,
            part.end - 1,
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            counts[4],
            counts[5]
        ));
    }
    s.push_str(&format!(
        "| **all** | | {} | {} | {} | {} | {} | {} |\n\n",
        totals[0], totals[1], totals[2], totals[3], totals[4], totals[5]
    ));
    s.push_str("| Frame | Position | Value | Command reached | Class | Effect observed |\n");
    s.push_str("|---|---|---|---|---|---|\n");
    for (i, v) in all.iter().enumerate() {
        let o = &out[&i];
        if o.class > Class::State {
            continue;
        }
        s.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} |\n",
            origins[v.origin].label,
            v.position,
            value_shown(v.value),
            command_reached(&v.frame),
            o.class as u8,
            o.effect
        ));
    }
    s.push_str("<!-- sieve:end -->");
    s
}

const README: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");

#[test]
fn r15_a_frame_of_cyclops_changed_by_one_byte_becomes_what_the_readme_lists() {
    let started = Instant::now();
    let origins = origins();
    let all = domain(&origins);
    let control = Mutex::new(Control {
        bench: known_state(),
        slots: Vec::new(),
    });
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    const CHUNK: usize = 128;
    let next = AtomicUsize::new(0);
    let out: Mutex<BTreeMap<usize, Outcome>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut mine = BTreeMap::new();
                loop {
                    let start = next.fetch_add(CHUNK, Ordering::Relaxed);
                    if start >= all.len() {
                        break;
                    }
                    let chunk = start..(start + CHUNK).min(all.len());
                    run_chunk(&all, chunk, &control, &mut mine);
                }
                out.lock().unwrap().append(&mut mine);
            });
        }
    });
    let out = out.into_inner().unwrap();
    assert_eq!(out.len(), all.len());
    let observed = block(&origins, &all, &out);
    eprintln!(
        "sieve: {} variants, {} control slots, {} threads, {:.1} s",
        all.len(),
        control.lock().unwrap().slots.len(),
        threads,
        started.elapsed().as_secs_f64()
    );

    let readme = std::fs::read_to_string(README).unwrap();
    let begin = readme
        .find("<!-- sieve:begin")
        .expect("the README's sieve block");
    let end = readme
        .find("<!-- sieve:end -->")
        .expect("the README's sieve block")
        + "<!-- sieve:end -->".len();
    if std::env::var_os("CYCLOPS_SIEVE_BLESS").is_some() {
        let written = format!("{}{}{}", &readme[..begin], observed, &readme[end..]);
        std::fs::write(README, written).unwrap();
        return;
    }
    let listed = &readme[begin..end];
    if listed != observed {
        let listed: Vec<&str> = listed.lines().collect();
        let seen: Vec<&str> = observed.lines().collect();
        let only_listed: Vec<&&str> = listed.iter().filter(|l| !seen.contains(l)).collect();
        let only_seen: Vec<&&str> = seen.iter().filter(|l| !listed.contains(l)).collect();
        panic!(
            "README.md and the sieve disagree.\nListed, not observed:\n{}\nObserved, not listed:\n{}\n\
             (CYCLOPS_SIEVE_BLESS=1 writes what is observed, once checked)",
            only_listed
                .iter()
                .map(|l| l.to_string())
                .collect::<Vec<_>>()
                .join("\n"),
            only_seen
                .iter()
                .map(|l| l.to_string())
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
}
