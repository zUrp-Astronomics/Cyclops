// SOURCE: cyclops — 4_Firmware/lx200/src/codec.rs, TeenAstro's value codec, ported to Rust
// AUTHOR: engineer
// DATE: 2026-10-17 (its reference copy at TeenAstro 1.6.12: 2026-10-18, #205)
// STATUS: active
//
// Ported from TeenAstro, `libraries/TeenAstroCommandDef/src/CommandCodec.cpp` and `CommandCodec.h`,
// at commit efe66bd9cc2c692418b5557efcceeed80137e894 (branch Release_1.6). The copy this repository
// keeps under `4_Firmware/fake-mount/upstream/libraries/TeenAstroCommandDef/src/` is now at
// dbf2e369a547dfb0f01c22679fc95dddc1e78a20 (1.6.12, #205), where both files are unchanged.
//
//   CommandCodec.cpp - Encoding / decoding helpers for TeenAstro LX200 protocol
//   Copyright (C) 2024 TeenAstro by Charles Lemaire
//   GNU General Public License v3 (upstream's LICENSE: GPL-3.0-or-later)
//
// This port is distributed under the GPL-3.0-only of the repository, which GPL-3.0-or-later permits.

//! TeenAstro's codec of the LX200 values, ported function for function from `CommandCodec.cpp`:
//! the board's own reading of `:Sr`/`:Sd` and its own writing of `:GR#`/`:GD#`, so that the server
//! answers with the board's bytes and accepts what the board accepts
//! (`tests/codec_vs_board.rs` proves it against the board's firmware). Only the functions the
//! server calls are ported: `char2RA`, `char2AZ`, `char2DEC` and `dateToYYYYMMDD`, which it never
//! called, were removed (#284; the server acknowledges `:SC`, `:SG`, `:SL`, `:St`, `:Sg` without
//! reading them).
//!
//! **Faithful, quirks included.** Each function keeps the C function's arithmetic in the same
//! order (the bytes of a formatted value depend on it) and its quirks, which a "fix" would turn into
//! a difference from the board:
//! - `hms_to_hms` does not check that minutes and seconds are numbers: `05:xx:yy` reads 05:00:00,
//!   as on the board (`atoi2`'s failure leaves the field at 0);
//! - `dms_to_double` in low precision accepts `sDD*MM:SS` and drops the seconds;
//! - `double_to_hms` rounds by adding 0.000139 h before truncating, and can write `24:00:00`.
//!
//! Where the C depends on the machine, the port follows **the board**, a Teensy 3.2 (ARM: `char`
//! is unsigned): in low precision, the tenth of a minute of `:Sr` is `byte - '0'` with the byte
//! unsigned. (The fake mount, compiled on x86-64 where `char` is signed, refuses there a byte above
//! 0x7F that the board accepts; no test sends one.)
//!
//! Strings are byte slices, read as C strings: up to the first NUL, if any.

/// The C string a slice holds: up to its first NUL.
fn c_str(s: &[u8]) -> &[u8] {
    match s.iter().position(|&b| b == 0) {
        Some(n) => &s[..n],
        None => s,
    }
}

/// `strtol(a, &end, 10)`: optional leading white space, an optional sign, decimal digits. `None`
/// when no digit is read (`end == a`). The values read here have at most three digits.
fn strtol10(a: &[u8]) -> Option<i64> {
    let a = c_str(a);
    let mut i = 0;
    while i < a.len() && matches!(a[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut negative = false;
    if i < a.len() && (a[i] == b'+' || a[i] == b'-') {
        negative = a[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut value: i64 = 0;
    while i < a.len() && a[i].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(a[i] - b'0'));
        i += 1;
    }
    if i == start {
        return None;
    }
    Some(if negative { -value } else { value })
}

/// `atoi2`: `strtol`, refused out of [-32767, 32768] or when nothing is read.
fn atoi2(a: &[u8]) -> Option<i32> {
    let l = strtol10(a)?;
    if !(-32767..=32768).contains(&l) {
        return None;
    }
    Some(l as i32)
}

/// The components `hmsToHms` reads: hours, minutes, tenths of a minute (low precision), seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hms {
    pub h: i32,
    pub m: i32,
    pub tenths: i32,
    pub s: i32,
}

/// `hmsToHms`: `HH:MM:SS` (high precision, 8 characters) or `HH:MM.T` (low precision, 7
/// characters) into its components, after the leading spaces. `None` where the C returns false.
pub fn hms_to_hms(hms: &[u8], high_precision: bool) -> Option<Hms> {
    let mut s = c_str(hms);
    while let [b' ', rest @ ..] = s {
        s = rest;
    }
    if high_precision {
        if s.len() != 8 {
            return None;
        }
    } else if s.len() != 7 {
        return None;
    }
    // The C initialises h1 to -1 and the others to 0, and ignores atoi2's failures.
    let h = atoi2(&s[0..2]).unwrap_or(-1);
    let mut m = 0;
    let mut tenths = 0;
    let mut sec = 0;
    if s[2] != b':' {
        return None;
    }
    if let Some(v) = atoi2(&s[3..5]) {
        m = v;
    }
    if high_precision {
        if s[5] != b':' {
            return None;
        }
        if let Some(v) = atoi2(&s[6..8]) {
            sec = v;
        }
    } else {
        if s[5] != b'.' {
            return None;
        }
        // The board's char is unsigned (module documentation).
        tenths = i32::from(s[6]) - i32::from(b'0');
    }
    if !(0..=23).contains(&h)
        || !(0..=59).contains(&m)
        || !(0..=599).contains(&tenths)
        || !(0..=59).contains(&sec)
    {
        return None;
    }
    Some(Hms {
        h,
        m,
        tenths,
        s: sec,
    })
}

/// `hmsToDouble`: `HH:MM:SS` or `HH:MM.T` into fractional hours.
pub fn hms_to_double(hms: &[u8], high_precision: bool) -> Option<f64> {
    let c = hms_to_hms(hms, high_precision)?;
    Some(
        f64::from(c.h)
            + f64::from(c.m) / 60.0
            + f64::from(c.tenths) / 600.0
            + f64::from(c.s) / 3600.0,
    )
}

/// `dmsToDouble`: `sDD?MM:SS` / `sDD?MM` (with `sign_present`) or `DDD?MM:SS` / `DDD?MM` into
/// fractional degrees, after the leading spaces. The degrees' separator is `:`, `*` or 0xDF (the
/// degree sign of the LX200 character set); the seconds', `:` or `'`. High precision wants the
/// seconds (9 characters); low precision takes 6 characters, or 9 and drops the seconds.
pub fn dms_to_double(dms: &[u8], sign_present: bool, high_precision: bool) -> Option<f64> {
    let mut s = c_str(dms);
    while let [b' ', rest @ ..] = s {
        s = rest;
    }
    let seconds_off = if high_precision {
        if s.len() != 9 {
            return None;
        }
        false
    } else if s.len() == 6 {
        true
    } else if s.len() == 9 {
        false
    } else {
        return None;
    };

    let mut i;
    let mut sign = 1.0;
    let d1;
    if sign_present {
        match s[0] {
            b'-' => sign = -1.0,
            b'+' => sign = 1.0,
            _ => return None,
        }
        d1 = atoi2(&s[1..3])?;
        i = 3;
    } else {
        d1 = atoi2(&s[0..3])?;
        i = 3;
    }
    if s[i] != b':' && s[i] != b'*' && s[i] != 223 {
        return None;
    }
    i += 1;
    let m1 = atoi2(&s[i..i + 2])?;
    i += 2;
    let mut s1 = 0;
    if high_precision && !seconds_off {
        if s[i] != b':' && s[i] != b'\'' {
            return None;
        }
        i += 1;
        if let Some(v) = atoi2(&s[i..i + 2]) {
            s1 = v;
        }
    }
    let (low, high) = if sign_present { (-90, 90) } else { (0, 360) };
    if d1 < low || d1 > high || !(0..=59).contains(&m1) || !(0..=59).contains(&s1) {
        return None;
    }
    Some(sign * (f64::from(d1) + f64::from(m1) / 60.0 + f64::from(s1) / 3600.0))
}

/// `doubleToHms`: fractional hours into `[-]HH:MM:SS` (high precision) or `[-]HH:MM.T` (low).
pub fn double_to_hms(f: f64, high_precision: bool) -> String {
    let f1 = f.abs() + 0.000139; // round to 1/2 arc-sec
    let h1 = f1.floor();
    let m1 = (f1 - h1) * 60.0;
    let mut s1 = m1 - m1.floor();
    let low_separator = !high_precision;
    if high_precision {
        s1 *= 60.0;
    } else {
        s1 *= 10.0;
    }
    let sign = if (s1 != 0.0 || m1 != 0.0 || h1 != 0.0) && f < 0.0 {
        "-"
    } else {
        ""
    };
    // sprintf("%s%02d:%02d:%02d") or ("%s%02d:%02d.%01d"), each value cast to int.
    if low_separator {
        format!("{sign}{:02}:{:02}.{:01}", h1 as i32, m1 as i32, s1 as i32)
    } else {
        format!("{sign}{:02}:{:02}:{:02}", h1 as i32, m1 as i32, s1 as i32)
    }
}

/// `doubleToDms`: fractional degrees into `[+/-]DD*MM:SS` (`sign_present`) or `DD*MM:SS`, with
/// three digits of degrees for `full_range`; without the seconds in low precision.
pub fn double_to_dms(f: f64, full_range: bool, sign_present: bool, high_precision: bool) -> String {
    let mut f1 = f;
    let mut negative = false;
    if f1 < 0.0 {
        f1 = -f1;
        negative = true;
    }
    f1 += 0.000139; // round to 1/2 arc-second
    let d1 = f1.floor() as i32;
    let m1 = (f1 - f64::from(d1)) * 60.0;
    let s1 = ((m1 - m1.floor()) * 60.0) as i32;
    let sign = if sign_present {
        if negative { "-" } else { "+" }
    } else {
        ""
    };
    let degrees = if full_range {
        format!("{d1:03}")
    } else {
        format!("{d1:02}")
    };
    if high_precision {
        format!("{sign}{degrees}*{:02}:{s1:02}", m1 as i32)
    } else {
        format!("{sign}{degrees}*{:02}", m1 as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::Duration;

    /// Runs `check` on its own thread and fails, by name, if it has not returned within 10 s of
    /// real time (the checks take microseconds). The codec's loops walk an index: a fault that
    /// stops it would hang the suite, unnamed, until the job's time limit — the bound turns the
    /// hang into a failure (B3 applied to the suite; CARTE.md, « How to read a row »).
    fn bounded(name: &str, check: impl FnOnce() + Send + 'static) {
        let bound = Duration::from_secs(10);
        let (done, finished) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            check();
            let _ = done.send(());
        });
        match finished.recv_timeout(bound) {
            Ok(()) => thread.join().unwrap(),
            Err(RecvTimeoutError::Timeout) => {
                panic!("{name}: the codec has not returned within {bound:?} of real time")
            }
            Err(RecvTimeoutError::Disconnected) => {
                if let Err(panic) = thread.join() {
                    std::panic::resume_unwind(panic);
                }
            }
        }
    }

    #[test]
    fn hours_are_read_in_both_precisions() {
        bounded("hours_are_read_in_both_precisions", || {
            assert_eq!(
                hms_to_double(b"05:34:32", true),
                Some(5.0 + 34.0 / 60.0 + 32.0 / 3600.0)
            );
            assert_eq!(
                hms_to_double(b"05:34.5", false),
                Some(5.0 + 34.0 / 60.0 + 5.0 / 600.0)
            );
            assert_eq!(hms_to_double(b"05:34.5", true), None);
            assert_eq!(hms_to_double(b"05:34:32", false), None);
            assert_eq!(
                hms_to_double(b"  05:34:32", true),
                hms_to_double(b"05:34:32", true)
            );
            assert_eq!(hms_to_double(b"24:00:00", true), None);
            assert_eq!(hms_to_double(b"05:60:00", true), None);
            // Upstream's quirk: minutes and seconds that are not numbers read as 0.
            assert_eq!(hms_to_double(b"05:xx:yy", true), Some(5.0));
        });
    }

    #[test]
    fn degrees_take_three_separators_and_two_forms() {
        bounded("degrees_take_three_separators_and_two_forms", || {
            let want = 22.0 + 0.0 / 60.0 + 52.0 / 3600.0;
            for form in [
                &b"+22*00:52"[..],
                b"+22\xdf00:52",
                b"+22:00:52",
                b"+22*00'52",
            ] {
                assert_eq!(dms_to_double(form, true, true), Some(want), "{form:?}");
            }
            assert_eq!(dms_to_double(b"+22*00", true, true), None);
            assert_eq!(dms_to_double(b"+22*00", true, false), Some(22.0));
            // Low precision takes the long form and drops its seconds.
            assert_eq!(dms_to_double(b"+22*00:52", true, false), Some(22.0));
            assert_eq!(dms_to_double(b"-05*30:00", true, true), Some(-5.5));
            assert_eq!(dms_to_double(b"22*00:52", true, true), None);
            assert_eq!(dms_to_double(b"+91*00:00", true, true), None);
            assert_eq!(dms_to_double(b"359*30:00", false, true), Some(359.5));
        });
    }

    #[test]
    fn values_are_written_as_the_board_writes_them() {
        assert_eq!(
            double_to_hms(5.0 + 34.0 / 60.0 + 32.0 / 3600.0, true),
            "05:34:32"
        );
        assert_eq!(
            double_to_hms(5.0 + 34.0 / 60.0 + 32.0 / 3600.0, false),
            "05:34.5"
        );
        assert_eq!(double_to_hms(23.99999, true), "24:00:00");
        assert_eq!(
            double_to_dms(22.0 + 52.0 / 3600.0, false, true, true),
            "+22*00:52"
        );
        assert_eq!(double_to_dms(-5.5, false, true, true), "-05*30:00");
        assert_eq!(double_to_dms(-5.5, false, true, false), "-05*30");
        assert_eq!(double_to_dms(2.35, true, true, false), "+002*21");
        assert_eq!(double_to_dms(271.5, true, false, true), "271*30:00");
    }

    #[test]
    fn white_space_before_a_number_is_skipped_as_strtol_skips_it() {
        bounded(
            "white_space_before_a_number_is_skipped_as_strtol_skips_it",
            || {
                // The frame layer drops spaces, CR and LF, not a tab, VT or FF: those reach the codec,
                // and `strtol` skips them before the digits (C11 § 7.22.1.4, `isspace`).
                assert_eq!(
                    hms_to_double(b"\t5:34:32", true),
                    Some(5.0 + 34.0 / 60.0 + 32.0 / 3600.0)
                );
                assert_eq!(
                    hms_to_double(b"05:\x0b4:32", true),
                    Some(5.0 + 4.0 / 60.0 + 32.0 / 3600.0)
                );
                assert_eq!(
                    dms_to_double(b"+22*\x0c0:52", true, true),
                    Some(22.0 + 52.0 / 3600.0)
                );
                // A field of white space only: no digit read, the field left at 0 (atoi2's failure).
                assert_eq!(hms_to_double(b"05:\t\t:00", true), Some(5.0));
                assert_eq!(hms_to_double(b"05:34:\t\t", true), Some(5.0 + 34.0 / 60.0));
            },
        );
    }

    #[test]
    fn the_unsigned_form_takes_0_to_360_degrees() {
        bounded("the_unsigned_form_takes_0_to_360_degrees", || {
            // `DDD*MM:SS`, upstream's `lowLimit` 0 and `highLimit` 360.
            assert_eq!(dms_to_double(b"000*30:00", false, true), Some(0.5));
            assert_eq!(dms_to_double(b"360*00:00", false, true), Some(360.0));
            assert_eq!(dms_to_double(b"-12*00:00", false, true), None);
            assert_eq!(dms_to_double(b"361*00:00", false, true), None);
        });
    }

    #[test]
    fn a_negative_value_keeps_its_sign_on_a_whole_minute_or_hour() {
        // Upstream writes the sign when any of hours, minutes, seconds is non-zero (after its
        // rounding, + 0.000139 h); these values land exactly on a whole minute, or a whole hour,
        // once rounded (0.499861 + 0.000139 is 0.5 in binary64, 1.999861 + 0.000139 is 2.0).
        assert_eq!(double_to_hms(-0.499_861, true), "-00:30:00");
        assert_eq!(double_to_hms(-1.999_861, true), "-02:00:00");
        assert_eq!(double_to_hms(-1.25, true), "-01:15:00");
        assert_eq!(double_to_hms(-1.25, false), "-01:15.0");
        // Zero has no sign.
        assert_eq!(double_to_hms(-0.0, true), "00:00:00");
    }
}
