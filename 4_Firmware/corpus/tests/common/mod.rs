// SOURCE: cyclops — 4_Firmware/corpus/tests/common/mod.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! What the corpus tests share: a FITS binary table written by hand, as `solve-field` writes its
//! `.corr` file, and a reference solution.

#![allow(dead_code)] // each test file uses part of it

use cyclops_corpus::reference::Reference;

/// One 80-character header card.
pub fn card(text: &str) -> String {
    format!("{text:<80}")
}

/// Pads `bytes` to whole 2880-byte blocks with `fill`.
pub fn pad(bytes: &mut Vec<u8>, fill: u8) {
    let len = bytes.len().div_ceil(2880) * 2880;
    bytes.resize(len, fill);
}

/// A FITS file: an empty primary HDU, then a binary table of the given columns (name, TFORM of
/// type `D`, `E`, `J` or `I`, values), big-endian.
pub fn fits_table(columns: &[(&str, &str, Vec<f64>)]) -> Vec<u8> {
    let width = |form: &str| match form {
        "D" => 8,
        "E" | "J" => 4,
        "I" => 2,
        _ => panic!("type {form}"),
    };
    let rows = columns.first().map_or(0, |c| c.2.len());
    let row_bytes: usize = columns.iter().map(|c| width(c.1)).sum();

    let mut file = Vec::new();
    for text in [
        "SIMPLE  =                    T",
        "BITPIX  =                    8",
        "NAXIS   =                    0",
        "END",
    ] {
        file.extend(card(text).bytes());
    }
    pad(&mut file, b' ');
    let mut header = vec![
        card("XTENSION= 'BINTABLE'           / binary table"),
        card("BITPIX  =                    8"),
        card("NAXIS   =                    2"),
        card(&format!("NAXIS1  = {row_bytes:>20}")),
        card(&format!("NAXIS2  = {rows:>20}")),
        card("PCOUNT  =                    0"),
        card("GCOUNT  =                    1"),
        card(&format!("TFIELDS = {:>20}", columns.len())),
    ];
    for (index, (name, form, _)) in columns.iter().enumerate() {
        let n = index + 1;
        header.push(card(&format!("TTYPE{n:<3}= '{name:<8}'")));
        header.push(card(&format!("TFORM{n:<3}= '{form}       ' / comment")));
    }
    header.push(card("END"));
    for text in header {
        file.extend(text.bytes());
    }
    pad(&mut file, b' ');
    for row in 0..rows {
        for (_, form, values) in columns {
            let value = values[row];
            match *form {
                "D" => file.extend(value.to_be_bytes()),
                "E" => file.extend((value as f32).to_be_bytes()),
                "J" => file.extend((value as i32).to_be_bytes()),
                "I" => file.extend((value as i16).to_be_bytes()),
                _ => unreachable!(),
            }
        }
    }
    pad(&mut file, 0);
    file
}

/// A reference solution: a 1000 × 750 image of a 10° field (36″ a pixel) centred on
/// (`ra`, `dec`), roll 30°, direct, fitted to 6″ over 40 stars.
pub fn reference(ra_deg: f64, dec_deg: f64) -> Reference {
    Reference {
        width: 1000,
        height: 750,
        ra_deg,
        dec_deg,
        roll_deg: 30.0,
        field_deg: 10.0,
        mirrored: false,
        matched_stars: 40,
        residual_rms_arcsec: 6.0,
    }
}

/// Replaces, in place, the first occurrence of `from` by `to`, of the same length: an edit of a
/// header card.
pub fn replace(file: &mut [u8], from: &str, to: &str) {
    assert_eq!(from.len(), to.len());
    let at = file
        .windows(from.len())
        .position(|w| w == from.as_bytes())
        .unwrap_or_else(|| panic!("no `{from}`"));
    file[at..at + to.len()].copy_from_slice(to.as_bytes());
}
