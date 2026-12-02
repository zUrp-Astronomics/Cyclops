// SOURCE: cyclops — 4_Firmware/corpus/tests/fits.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! The FITS binary-table reader: the columns asked for, by name, whatever their place and the
//! columns around them; and every file it cannot read right refused.

mod common;

use cyclops_corpus::fits::read_columns;

fn table() -> Vec<u8> {
    common::fits_table(&[
        ("index_id", "J", vec![-3.0, 70_000.0, 5.0]),
        ("field_ra", "D", vec![0.125, 359.875, 180.0]),
        ("flux", "E", vec![1.5, -2.25, 1e6]),
        ("field_y", "I", vec![-7.0, 12.0, 300.0]),
        ("FIELD_DEC", "D", vec![-89.5, 0.0, 45.0]),
    ])
}

#[test]
fn columns_are_read_by_name_in_the_order_asked() {
    let columns = read_columns(
        &table(),
        &["field_dec", "field_ra", "index_id", "flux", "field_y"],
    )
    .unwrap();
    assert_eq!(
        columns,
        vec![
            vec![-89.5, 0.0, 45.0],
            vec![0.125, 359.875, 180.0],
            vec![-3.0, 70_000.0, 5.0],
            vec![1.5, -2.25, 1e6],
            vec![-7.0, 12.0, 300.0],
        ]
    );
}

#[test]
fn an_empty_table_gives_empty_columns() {
    let file = common::fits_table(&[("field_ra", "D", vec![])]);
    assert_eq!(read_columns(&file, &["field_ra"]), Ok(vec![vec![]]));
}

#[test]
fn a_primary_hdu_with_data_is_stepped_over() {
    // A primary image of 3 × 2 16-bit values before the table.
    let table = table();
    let mut file = Vec::new();
    for text in [
        "SIMPLE  =                    T",
        "BITPIX  =                   16",
        "NAXIS   =                    2",
        "NAXIS1  =                    3",
        "NAXIS2  =                    2",
        "END",
    ] {
        file.extend(common::card(text).bytes());
    }
    common::pad(&mut file, b' ');
    file.extend([0x7Fu8; 12]);
    common::pad(&mut file, 0);
    file.extend_from_slice(&table[2880..]);
    assert_eq!(
        read_columns(&file, &["field_ra"]).unwrap(),
        vec![vec![0.125, 359.875, 180.0]]
    );
}

#[test]
fn what_cannot_be_read_right_is_refused() {
    let good = table();
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("not FITS", b"hello".repeat(1000), "SIMPLE"),
        (
            "no extension",
            good[..2880].to_vec(),
            "ends inside a header",
        ),
        (
            "cut in the data",
            good[..good.len() - 2880].to_vec(),
            "ends inside the table",
        ),
        ("a missing column", good.clone(), "no column `index_ra`"),
        (
            "an image extension",
            {
                let mut file = good.clone();
                common::replace(&mut file, "XTENSION= 'BINTABLE'", "XTENSION= 'IMAGE   '");
                file
            },
            "not a binary table",
        ),
    ];
    for (name, file, reason) in cases {
        let names: &[&str] = if name == "a missing column" {
            &["field_ra", "index_ra"]
        } else {
            &["field_ra"]
        };
        let error = read_columns(&file, names).expect_err(name);
        assert!(error.contains(reason), "{name}: {error}");
    }
}

#[test]
fn a_row_width_that_does_not_match_its_columns_is_refused() {
    let mut file = table();
    // NAXIS1 is 26 (4 + 8 + 4 + 2 + 8): claim 27.
    common::replace(
        &mut file,
        "NAXIS1  =                   26",
        "NAXIS1  =                   27",
    );
    let error = read_columns(&file, &["field_ra"]).unwrap_err();
    assert!(error.contains("NAXIS1 says 27"), "{error}");
}

#[test]
fn a_column_that_is_not_a_scalar_number_is_refused() {
    // A string of 8 characters: the same width as the double it replaces.
    let mut file = common::fits_table(&[("field_ra", "D", vec![1.0])]);
    common::replace(&mut file, "TFORM1  = 'D       '", "TFORM1  = '8A      '");
    let error = read_columns(&file, &["field_ra"]).unwrap_err();
    assert!(error.contains("not a scalar number"), "{error}");
}
