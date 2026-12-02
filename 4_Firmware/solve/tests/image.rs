// SOURCE: cyclops — 4_Firmware/solve/tests/image.rs
// AUTHOR: engineer
// DATE: 2026-10-11 (revised 2026-10-19, #268: the JPEG tests, to the corpus; 2026-10-21, #321: a
// frame of several lines one byte short)
// STATUS: active

//! The input image: a raw Bayer frame unpacked and summed by 2×2 superpixel, a raw monochrome
//! frame unpacked pixel for pixel, a luminance buffer checked, and every frame or buffer that
//! cannot be an image refused.

mod common;

use cyclops_capture::frame_file::{self, FrameHeader};
use cyclops_solve::image::{
    BAYER_PIXEL_FORMATS, Image, ImageError, MAX_PIXELS, MONO_PIXEL_FORMATS,
};
use cyclops_solve::synthetic;

/// A frame header for `width × height` sites of `format`, the data's geometry as given.
fn header(format: &str, width: u32, height: u32, stride: u32) -> FrameHeader {
    let (mut header, _) = synthetic::raw_frame(&[0.0; 4], 2, 2, 77);
    header.pixel_format = format.into();
    header.width = width;
    header.height = height;
    header.stride = stride;
    header.data_bytes = u64::from(stride) * u64::from(height);
    header
}

/// Packs `sites` (rows of 12-bit values, even width) as SRGGB12_CSI2P lines of `stride` bytes.
fn pack12(rows: &[&[u16]], stride: usize) -> Vec<u8> {
    let mut data = Vec::new();
    for row in rows {
        let mut line: Vec<u8> = row
            .chunks(2)
            .flat_map(|p| {
                [
                    (p[0] >> 4) as u8,
                    (p[1] >> 4) as u8,
                    (((p[1] & 0xF) << 4) | (p[0] & 0xF)) as u8,
                ]
            })
            .collect();
        line.resize(stride, 0xEE); // padding must be ignored
        data.extend(line);
    }
    data
}

/// Packs rows of 10-bit values (width a multiple of 4) as SRGGB10_CSI2P lines of `stride` bytes.
fn pack10(rows: &[&[u16]], stride: usize) -> Vec<u8> {
    let mut data = Vec::new();
    for row in rows {
        let mut line: Vec<u8> = row
            .chunks(4)
            .flat_map(|p| {
                let low = p
                    .iter()
                    .enumerate()
                    .fold(0u8, |acc, (i, v)| acc | (((v & 3) as u8) << (2 * i)));
                [
                    (p[0] >> 2) as u8,
                    (p[1] >> 2) as u8,
                    (p[2] >> 2) as u8,
                    (p[3] >> 2) as u8,
                    low,
                ]
            })
            .collect();
        line.resize(stride, 0xEE);
        data.extend(line);
    }
    data
}

const ROW0: [u16; 4] = [1, 2, 4000, 4095];
const ROW1: [u16; 4] = [10, 20, 30, 0];

#[test]
fn a_12_bit_frame_is_summed_by_2x2_cell() {
    let data = pack12(&[&ROW0, &ROW1], 8);
    let image = Image::from_frame(&header("SRGGB12_CSI2P", 4, 2, 8), &data).unwrap();
    assert_eq!((image.width(), image.height()), (2, 1));
    assert_eq!(image.pixels(), &[33.0, 8125.0]);
    assert_eq!(image.sensor_timestamp_ns(), Some(77));
}

#[test]
fn a_10_bit_frame_is_summed_by_2x2_cell() {
    let rows: [&[u16]; 2] = [&[1, 2, 1000, 1023], &[10, 20, 30, 0]];
    let data = pack10(&rows, 5);
    let image = Image::from_frame(&header("SRGGB10_CSI2P", 4, 2, 5), &data).unwrap();
    assert_eq!(image.pixels(), &[33.0, 2053.0]);
}

#[test]
fn every_bayer_order_gives_the_same_image() {
    let data = pack12(&[&ROW0, &ROW1], 6);
    for format in &BAYER_PIXEL_FORMATS[..4] {
        let image = Image::from_frame(&header(format, 4, 2, 6), &data).unwrap();
        assert_eq!(image.pixels(), &[33.0, 8125.0], "{format}");
    }
}

#[test]
fn an_incomplete_last_cell_is_dropped() {
    // 5 × 3 sites: two whole cells on the first two lines; the fifth column and third line go.
    let rows: [&[u16]; 3] = [&[1, 1, 2, 2, 9], &[1, 1, 2, 2, 9], &[9, 9, 9, 9, 9]];
    let padded: Vec<Vec<u16>> = rows
        .iter()
        .map(|r| {
            let mut r = r.to_vec();
            r.push(0); // the packing works by pairs; the sixth value is not read
            r
        })
        .collect();
    let refs: Vec<&[u16]> = padded.iter().map(|r| r.as_slice()).collect();
    let data = pack12(&refs, 9);
    let image = Image::from_frame(&header("SRGGB12_CSI2P", 5, 3, 9), &data).unwrap();
    assert_eq!((image.width(), image.height()), (2, 1));
    assert_eq!(image.pixels(), &[4.0, 8.0]);
}

#[test]
fn a_synthetic_frame_reads_back_as_its_image() {
    // Each site holds a quarter of its pixel, rounded and clipped to 12 bits.
    let pixels = [0.0, 3.0, 400.0, 16_380.0, 20_000.0, -5.0];
    let (header, data) = synthetic::raw_frame(&pixels, 3, 2, 5);
    let mut file = header.encode().unwrap().into_bytes();
    file.extend_from_slice(&data);
    let (header, data) = frame_file::parse(&file).unwrap();
    let image = Image::from_frame(&header, data).unwrap();
    assert_eq!(image.pixels(), &[0.0, 4.0, 400.0, 16_380.0, 16_380.0, 0.0]);
    assert_eq!(image.sensor_timestamp_ns(), Some(5));
}

#[test]
fn a_10_bit_mono_frame_is_read_pixel_for_pixel() {
    // R10_CSI2P, the monochrome IMX296's format: packed as SRGGB10_CSI2P, no cell summed.
    assert_eq!(MONO_PIXEL_FORMATS[0], "R10_CSI2P");
    let rows: [&[u16]; 2] = [&[1, 2, 1000, 1023], &[10, 20, 30, 0]];
    let data = pack10(&rows, 7);
    let image = Image::from_frame(&header("R10_CSI2P", 4, 2, 7), &data).unwrap();
    assert_eq!((image.width(), image.height()), (4, 2));
    assert_eq!(
        image.pixels(),
        &[1.0, 2.0, 1000.0, 1023.0, 10.0, 20.0, 30.0, 0.0]
    );
    assert_eq!(image.sensor_timestamp_ns(), Some(77));
}

#[test]
fn a_12_bit_mono_frame_is_read_pixel_for_pixel() {
    let data = pack12(&[&ROW0, &ROW1], 6);
    let image = Image::from_frame(&header("R12_CSI2P", 4, 2, 6), &data).unwrap();
    assert_eq!((image.width(), image.height()), (4, 2));
    assert_eq!(
        image.pixels(),
        &[1.0, 2.0, 4000.0, 4095.0, 10.0, 20.0, 30.0, 0.0]
    );
}

#[test]
fn a_mono_frame_keeps_an_odd_line_and_column() {
    // 5 × 3 pixels: nothing is dropped, there is no cell. The 10-bit packing works by fours.
    let rows: [&[u16]; 3] = [
        &[1, 2, 3, 4, 5, 0, 0, 0],
        &[6, 7, 8, 9, 10, 0, 0, 0],
        &[11; 8],
    ];
    let data = pack10(&rows, 10);
    let image = Image::from_frame(&header("R10_CSI2P", 5, 3, 10), &data).unwrap();
    assert_eq!((image.width(), image.height()), (5, 3));
    assert_eq!(
        image.pixels(),
        &[
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 11.0, 11.0, 11.0, 11.0
        ]
    );
}

#[test]
fn a_synthetic_mono_frame_reads_back_as_its_image() {
    // Each pixel rounded and clipped to 10 bits; a width that is not a multiple of four.
    let pixels = [0.0, 3.4, 400.6, 1023.0, 2000.0, -5.0, 7.0, 8.0, 9.0, 10.0];
    let (header, data) = synthetic::raw_mono_frame(&pixels, 5, 2, 9);
    assert_eq!(header.pixel_format, "R10_CSI2P");
    assert_eq!((header.width, header.height), (5, 2));
    let mut file = header.encode().unwrap().into_bytes();
    file.extend_from_slice(&data);
    let (header, data) = frame_file::parse(&file).unwrap();
    let image = Image::from_frame(&header, data).unwrap();
    assert_eq!(
        image.pixels(),
        &[0.0, 3.0, 401.0, 1023.0, 1023.0, 0.0, 7.0, 8.0, 9.0, 10.0]
    );
    assert_eq!(image.sensor_timestamp_ns(), Some(9));
}

#[test]
fn a_mono_frame_with_a_short_stride_or_data_is_refused() {
    assert_eq!(
        Image::from_frame(&header("R10_CSI2P", 8, 2, 9), &[0; 18]),
        Err(ImageError::Stride {
            stride: 9,
            needed: 10
        })
    );
    assert_eq!(
        Image::from_frame(&header("R12_CSI2P", 4, 2, 8), &[0; 13]),
        Err(ImageError::Data {
            data_bytes: 13,
            needed: 14
        })
    );
}

#[test]
fn an_unknown_pixel_format_is_refused() {
    for format in [
        "RGB888",
        "SRGGB12",
        "SRGGB16",
        "YUV420",
        "srggb12_csi2p",
        "R10",
        "R8",
        "r10_csi2p",
    ] {
        assert_eq!(
            Image::from_frame(&header(format, 4, 2, 8), &[0; 16]),
            Err(ImageError::PixelFormat(format.into()))
        );
    }
}

#[test]
fn a_stride_shorter_than_a_line_is_refused() {
    assert_eq!(
        Image::from_frame(&header("SRGGB12_CSI2P", 4, 2, 5), &[0; 10]),
        Err(ImageError::Stride {
            stride: 5,
            needed: 6
        })
    );
    assert_eq!(
        Image::from_frame(&header("SRGGB10_CSI2P", 8, 2, 9), &[0; 18]),
        Err(ImageError::Stride {
            stride: 9,
            needed: 10
        })
    );
}

#[test]
fn data_shorter_than_its_lines_is_refused() {
    assert_eq!(
        Image::from_frame(&header("SRGGB12_CSI2P", 4, 2, 8), &[0; 13]),
        Err(ImageError::Data {
            data_bytes: 13,
            needed: 14
        })
    );
}

#[test]
fn a_frame_of_several_lines_one_byte_short_is_refused() {
    // The data a frame needs is every stride but the last, then one line: `stride × (height − 1)
    // + line`. At two lines `× 1` hides the product; at three lines and more it does not (#321).
    // A 12-bit line of 4 pixels is 6 bytes; a 10-bit line of 8 pixels, 10 bytes.
    for (format, width, height, stride, line) in [
        ("R12_CSI2P", 4, 3, 8, 6),
        ("R10_CSI2P", 8, 5, 12, 10),
        ("SRGGB12_CSI2P", 4, 4, 8, 6),
        ("SRGGB10_CSI2P", 8, 6, 16, 10),
    ] {
        let needed = u64::from(stride) * u64::from(height - 1) + line;
        let header = header(format, width, height, stride);
        let data = vec![0; needed as usize];
        assert!(
            Image::from_frame(&header, &data).is_ok(),
            "{format} {width}×{height}, stride {stride}: {needed} bytes are enough"
        );
        assert_eq!(
            Image::from_frame(&header, &data[..needed as usize - 1]),
            Err(ImageError::Data {
                data_bytes: needed - 1,
                needed
            }),
            "{format} {width}×{height}, stride {stride}"
        );
    }
}

#[test]
fn a_frame_without_a_whole_cell_is_refused() {
    assert_eq!(
        Image::from_frame(&header("SRGGB12_CSI2P", 1, 2, 3), &[0; 6]),
        Err(ImageError::Empty {
            width: 0,
            height: 1
        })
    );
}

#[test]
fn the_largest_frame_fits_and_a_larger_one_does_not() {
    // An image of the IMX477's full frame size is accepted, one column more is not.
    let side = (4056u32, 3040u32);
    assert_eq!(u64::from(side.0) * u64::from(side.1), MAX_PIXELS);
    let pixels = vec![0.0; MAX_PIXELS as usize];
    assert!(Image::from_luminance(side.0, side.1, pixels).is_ok());
    assert_eq!(
        Image::from_luminance(4057, 3040, Vec::new()),
        Err(ImageError::TooLarge {
            width: 4057,
            height: 3040
        })
    );
}

#[test]
fn a_luminance_buffer_is_checked() {
    assert_eq!(
        Image::from_luminance(0, 5, Vec::new()),
        Err(ImageError::Empty {
            width: 0,
            height: 5
        })
    );
    assert_eq!(
        Image::from_luminance(2, 2, vec![0.0; 3]),
        Err(ImageError::Length {
            expected: 4,
            actual: 3
        })
    );
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            Image::from_luminance(2, 2, vec![0.0, 1.0, bad, 3.0]),
            Err(ImageError::NotFinite { index: 2 })
        );
    }
    let image = Image::from_luminance(2, 1, vec![1.5, -2.0]).unwrap();
    assert_eq!(image.pixels(), &[1.5, -2.0]);
    assert_eq!(image.sensor_timestamp_ns(), None);
}
