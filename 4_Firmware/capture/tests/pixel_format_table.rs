// SOURCE: cyclops — 4_Firmware/capture/tests/pixel_format_table.rs
// AUTHOR: engineer
// DATE: 2026-10-17 (#145)
// STATUS: active

//! The table of pixel formats libcamera-rs 0.7.0 compiles for libcamera 0.7.x
//! (`vendor/libcamera/versioned_files/0.7.0/pixel_format_info.rs`), read as data: the PC has no
//! libcamera, and the crate builds only against it. `cyclops-capture` asks that table for the
//! depth of the format libcamera configured (`PixelFormat::info`, `capture/src/camera.rs`), and the
//! crate finds an entry by its key, fourcc **and** modifier, the first that matches
//! (`PixelFormat::info_entry`, `vendor/libcamera/src/pixel_format.rs`). As published, the table
//! gave every packed format the modifier 0: `R10_CSI2P`, the IMX296's, was not found at all
//! (`no description of pixel format R10_CSI2P`, on the card), and `R12` was found as `R12_CSI2P`.
//! `vendor/libcamera.patch` corrects it (`vendor/README.md`); these tests hold it.
//!
//! The reference is libcamera's own, at the tag the images build (`v0.7.2+rpt20261009`):
//! `src/libcamera/formats.yaml` (each format's DRM fourcc and modifier) and
//! `include/linux/drm_fourcc.h` (their values), transcribed below.

use std::collections::{BTreeMap, BTreeSet};

const TABLE: &str =
    include_str!("../../vendor/libcamera/versioned_files/0.7.0/pixel_format_info.rs");

/// `fourcc_mod_code(vendor, val)`: the vendor in the top byte, the value below it.
const fn fourcc_mod_code(vendor: u64, value: u64) -> u64 {
    (vendor << 56) | (value & 0x00ff_ffff_ffff_ffff)
}
/// `DRM_FORMAT_MOD_LINEAR`, the modifier of a format that has none.
const LINEAR: u64 = 0;
/// `MIPI_FORMAT_MOD_CSI2_PACKED`, `fourcc_mod_code(MIPI, 1)`, `DRM_FORMAT_MOD_VENDOR_MIPI` 0x0b.
const CSI2_PACKED: u64 = fourcc_mod_code(0x0b, 1);
/// `IPU3_FORMAT_MOD_PACKED`, `fourcc_mod_code(INTEL, 13)`, `DRM_FORMAT_MOD_VENDOR_INTEL` 0x01.
const IPU3_PACKED: u64 = fourcc_mod_code(0x01, 13);
/// `PISP_FORMAT_MOD_COMPRESS_MODE1`, `fourcc_mod_code(RPI, 1)`, `DRM_FORMAT_MOD_VENDOR_RPI` 0x0c.
const PISP_COMPRESS_MODE1: u64 = fourcc_mod_code(0x0c, 1);
/// `DRM_FORMAT_BIG_ENDIAN`, or-ed into the fourcc of a big-endian format.
const BIG_ENDIAN: u32 = 1 << 31;

/// libcamera's formats, from `formats.yaml`: the name, the four characters of the DRM fourcc
/// (`fourcc_code(a, b, c, d)`), big-endian, the modifier.
const LIBCAMERA_FORMATS: &[(&str, [u8; 4], bool, u64)] = &[
    ("R8", *b"R8  ", false, LINEAR),
    ("R10", *b"R10 ", false, LINEAR),
    ("R12", *b"R12 ", false, LINEAR),
    ("R16", *b"R16 ", false, LINEAR),
    ("RGB565", *b"RG16", false, LINEAR),
    ("RGB565_BE", *b"RG16", true, LINEAR),
    ("RGB888", *b"RG24", false, LINEAR),
    ("BGR888", *b"BG24", false, LINEAR),
    ("XRGB8888", *b"XR24", false, LINEAR),
    ("XBGR8888", *b"XB24", false, LINEAR),
    ("RGBX8888", *b"RX24", false, LINEAR),
    ("BGRX8888", *b"BX24", false, LINEAR),
    ("ARGB8888", *b"AR24", false, LINEAR),
    ("ABGR8888", *b"AB24", false, LINEAR),
    ("RGBA8888", *b"RA24", false, LINEAR),
    ("BGRA8888", *b"BA24", false, LINEAR),
    ("RGB161616", *b"RG48", false, LINEAR),
    ("BGR161616", *b"BG48", false, LINEAR),
    ("YUYV", *b"YUYV", false, LINEAR),
    ("YVYU", *b"YVYU", false, LINEAR),
    ("UYVY", *b"UYVY", false, LINEAR),
    ("VYUY", *b"VYUY", false, LINEAR),
    ("AVUY8888", *b"AVUY", false, LINEAR),
    ("XVUY8888", *b"XVUY", false, LINEAR),
    ("NV12", *b"NV12", false, LINEAR),
    ("NV21", *b"NV21", false, LINEAR),
    ("NV16", *b"NV16", false, LINEAR),
    ("NV61", *b"NV61", false, LINEAR),
    ("NV24", *b"NV24", false, LINEAR),
    ("NV42", *b"NV42", false, LINEAR),
    ("YUV420", *b"YU12", false, LINEAR),
    ("YVU420", *b"YV12", false, LINEAR),
    ("YUV422", *b"YU16", false, LINEAR),
    ("YVU422", *b"YV16", false, LINEAR),
    ("YUV444", *b"YU24", false, LINEAR),
    ("YVU444", *b"YV24", false, LINEAR),
    ("MJPEG", *b"MJPG", false, LINEAR),
    ("SRGGB8", *b"RGGB", false, LINEAR),
    ("SGRBG8", *b"GRBG", false, LINEAR),
    ("SGBRG8", *b"GBRG", false, LINEAR),
    ("SBGGR8", *b"BA81", false, LINEAR),
    ("SRGGB10", *b"RG10", false, LINEAR),
    ("SGRBG10", *b"BA10", false, LINEAR),
    ("SGBRG10", *b"GB10", false, LINEAR),
    ("SBGGR10", *b"BG10", false, LINEAR),
    ("SRGGB12", *b"RG12", false, LINEAR),
    ("SGRBG12", *b"BA12", false, LINEAR),
    ("SGBRG12", *b"GB12", false, LINEAR),
    ("SBGGR12", *b"BG12", false, LINEAR),
    ("SRGGB14", *b"RG14", false, LINEAR),
    ("SGRBG14", *b"BA14", false, LINEAR),
    ("SGBRG14", *b"GB14", false, LINEAR),
    ("SBGGR14", *b"BG14", false, LINEAR),
    ("SRGGB16", *b"RGB6", false, LINEAR),
    ("SGRBG16", *b"GR16", false, LINEAR),
    ("SGBRG16", *b"GB16", false, LINEAR),
    ("SBGGR16", *b"BYR2", false, LINEAR),
    ("R10_CSI2P", *b"R10 ", false, CSI2_PACKED),
    ("R12_CSI2P", *b"R12 ", false, CSI2_PACKED),
    ("SRGGB10_CSI2P", *b"RG10", false, CSI2_PACKED),
    ("SGRBG10_CSI2P", *b"BA10", false, CSI2_PACKED),
    ("SGBRG10_CSI2P", *b"GB10", false, CSI2_PACKED),
    ("SBGGR10_CSI2P", *b"BG10", false, CSI2_PACKED),
    ("SRGGB12_CSI2P", *b"RG12", false, CSI2_PACKED),
    ("SGRBG12_CSI2P", *b"BA12", false, CSI2_PACKED),
    ("SGBRG12_CSI2P", *b"GB12", false, CSI2_PACKED),
    ("SBGGR12_CSI2P", *b"BG12", false, CSI2_PACKED),
    ("SRGGB14_CSI2P", *b"RG14", false, CSI2_PACKED),
    ("SGRBG14_CSI2P", *b"BA14", false, CSI2_PACKED),
    ("SGBRG14_CSI2P", *b"GB14", false, CSI2_PACKED),
    ("SBGGR14_CSI2P", *b"BG14", false, CSI2_PACKED),
    ("SRGGB10_IPU3", *b"RG10", false, IPU3_PACKED),
    ("SGRBG10_IPU3", *b"BA10", false, IPU3_PACKED),
    ("SGBRG10_IPU3", *b"GB10", false, IPU3_PACKED),
    ("SBGGR10_IPU3", *b"BG10", false, IPU3_PACKED),
    ("RGGB_PISP_COMP1", *b"RGB6", false, PISP_COMPRESS_MODE1),
    ("GRBG_PISP_COMP1", *b"GR16", false, PISP_COMPRESS_MODE1),
    ("GBRG_PISP_COMP1", *b"GB16", false, PISP_COMPRESS_MODE1),
    ("BGGR_PISP_COMP1", *b"BYR2", false, PISP_COMPRESS_MODE1),
    ("MONO_PISP_COMP1", *b"R16 ", false, PISP_COMPRESS_MODE1),
];

fn fourcc(code: [u8; 4]) -> u32 {
    u32::from_le_bytes(code)
}

/// One entry of the table, the fields Cyclops depends on.
#[derive(Debug)]
struct Entry {
    name: String,
    fourcc: u32,
    modifier: u64,
    bits_per_pixel: u32,
    packed: bool,
}

/// The value of `key: value,` in an entry's line.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let start = line
        .find(&format!(" {key}: "))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
        + key.len()
        + 3;
    let rest = &line[start..];
    let end = rest
        .find(',')
        .unwrap_or_else(|| panic!("{key} not ended in {line}"));
    rest[..end].trim()
}

fn hex<T: TryFrom<u64>>(value: &str) -> T {
    let parsed = u64::from_str_radix(value.trim_start_matches("0x"), 16)
        .unwrap_or_else(|error| panic!("{value}: {error}"));
    T::try_from(parsed).unwrap_or_else(|_| panic!("{value} out of range"))
}

fn table() -> Vec<Entry> {
    let entries: Vec<Entry> = TABLE
        .lines()
        .filter(|line| line.trim_start().starts_with("PixelFormatInfoData {"))
        .map(|line| Entry {
            name: field(line, "name").trim_matches('"').to_string(),
            fourcc: hex(field(line, "fourcc")),
            modifier: hex(field(line, "modifier")),
            bits_per_pixel: field(line, "bits_per_pixel")
                .parse()
                .expect("bits_per_pixel"),
            packed: field(line, "packed").parse().expect("packed"),
        })
        .collect();
    assert_eq!(
        entries.len(),
        LIBCAMERA_FORMATS.len(),
        "the table does not hold one entry per libcamera format"
    );
    entries
}

/// What `PixelFormat::info_entry` finds: the first entry whose fourcc and modifier both match.
fn lookup(entries: &[Entry], fourcc: u32, modifier: u64) -> Option<&Entry> {
    entries
        .iter()
        .find(|entry| entry.fourcc == fourcc && entry.modifier == modifier)
}

#[test]
fn every_entry_has_libcamera_s_fourcc_and_modifier() {
    let entries = table();
    let found: BTreeMap<&str, (u32, u64)> = entries
        .iter()
        .map(|entry| (entry.name.as_str(), (entry.fourcc, entry.modifier)))
        .collect();
    let mut wrong = Vec::new();
    for &(name, code, big_endian, modifier) in LIBCAMERA_FORMATS {
        let want = (
            fourcc(code) | if big_endian { BIG_ENDIAN } else { 0 },
            modifier,
        );
        match found.get(name) {
            Some(&got) if got == want => {}
            got => wrong.push(format!(
                "{name}: table {:x?}, libcamera ({:#010x}, {:#018x})",
                got, want.0, want.1
            )),
        }
    }
    assert!(
        wrong.is_empty(),
        "entries unlike libcamera's:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn every_csi2_packed_format_carries_the_mipi_modifier() {
    let entries = table();
    let csi2p: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.name.ends_with("_CSI2P"))
        .collect();
    assert_eq!(csi2p.len(), 14, "libcamera has 14 CSI-2 packed formats");
    for entry in csi2p {
        assert_eq!(
            entry.modifier, CSI2_PACKED,
            "{} does not carry MIPI_FORMAT_MOD_CSI2_PACKED",
            entry.name
        );
        assert!(entry.packed, "{} is not described as packed", entry.name);
    }
}

#[test]
fn every_key_is_unique() {
    let entries = table();
    let mut seen = BTreeSet::new();
    let doubles: Vec<String> = entries
        .iter()
        .filter(|entry| !seen.insert((entry.fourcc, entry.modifier)))
        .map(|entry| {
            let first = lookup(&entries, entry.fourcc, entry.modifier).expect("seen");
            format!(
                "{} has the key of {} ({:#010x}, {:#018x})",
                entry.name, first.name, entry.fourcc, entry.modifier
            )
        })
        .collect();
    assert!(
        doubles.is_empty(),
        "keys found twice:\n{}",
        doubles.join("\n")
    );
}

#[test]
fn an_unpacked_format_is_found_unpacked_with_its_depth() {
    let entries = table();
    for (name, code, bits) in [
        ("R8", *b"R8  ", 8),
        ("R10", *b"R10 ", 10),
        ("R12", *b"R12 ", 12),
        ("R16", *b"R16 ", 16),
        ("SRGGB10", *b"RG10", 10),
        ("SGRBG10", *b"BA10", 10),
        ("SGBRG10", *b"GB10", 10),
        ("SBGGR10", *b"BG10", 10),
        ("SRGGB12", *b"RG12", 12),
        ("SGRBG12", *b"BA12", 12),
        ("SGBRG12", *b"GB12", 12),
        ("SBGGR12", *b"BG12", 12),
        ("SRGGB16", *b"RGB6", 16),
    ] {
        let entry =
            lookup(&entries, fourcc(code), LINEAR).unwrap_or_else(|| panic!("{name} is not found"));
        assert_eq!(entry.name, name, "{name} is found as {}", entry.name);
        assert!(!entry.packed, "{name} is found packed");
        assert_eq!(entry.bits_per_pixel, bits, "{name}'s depth");
    }
}

#[test]
fn a_packed_format_is_found_packed_with_its_depth() {
    let entries = table();
    // R10_CSI2P: the IMX296's (`cam --list`, on the card); the Bayer ones: the IMX477's, whose
    // modes are 10 and 12 bits, in the order its flips give.
    for (name, code, bits) in [
        ("R10_CSI2P", *b"R10 ", 10),
        ("R12_CSI2P", *b"R12 ", 12),
        ("SRGGB10_CSI2P", *b"RG10", 10),
        ("SGRBG10_CSI2P", *b"BA10", 10),
        ("SGBRG10_CSI2P", *b"GB10", 10),
        ("SBGGR10_CSI2P", *b"BG10", 10),
        ("SRGGB12_CSI2P", *b"RG12", 12),
        ("SGRBG12_CSI2P", *b"BA12", 12),
        ("SGBRG12_CSI2P", *b"GB12", 12),
        ("SBGGR12_CSI2P", *b"BG12", 12),
    ] {
        let entry = lookup(&entries, fourcc(code), CSI2_PACKED)
            .unwrap_or_else(|| panic!("{name} is not found"));
        assert_eq!(entry.name, name, "{name} is found as {}", entry.name);
        assert!(entry.packed, "{name} is found unpacked");
        assert_eq!(entry.bits_per_pixel, bits, "{name}'s depth");
    }
}
