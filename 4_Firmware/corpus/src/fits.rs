// SOURCE: cyclops — 4_Firmware/corpus/src/fits.rs
// AUTHOR: engineer
// DATE: 2026-10-12
// STATUS: active

//! Just enough of FITS to read the numeric columns of a binary table: the `.corr` file in which
//! astrometry.net's `solve-field` writes the stars it matched (`reference.rs`). The tools
//! astrometry.net installs print a WCS as text, but not a table, and a FITS library would be a
//! dependency for some sixty lines.
//!
//! What is read: the primary HDU's header (its data, if any, is skipped), then the first
//! extension, which must be a `BINTABLE`; the columns asked for by name (`TTYPEn`), of scalar
//! numeric type (`TFORMn` `D`, `E`, `K`, `J`, `I` or `B`, repeat count 1), read big-endian as
//! FITS stores them. Anything else is refused with its reason, never guessed.

/// A FITS file is made of blocks of 2880 bytes; a header of 80-character cards.
const BLOCK: usize = 2880;
const CARD: usize = 80;

/// A header: its cards as (keyword, value) pairs, and the bytes it takes (whole blocks).
struct Header {
    cards: Vec<(String, String)>,
    bytes: usize,
}

impl Header {
    fn read(file: &[u8], start: usize) -> Result<Header, String> {
        let mut cards = Vec::new();
        let mut offset = start;
        loop {
            let card = file
                .get(offset..offset + CARD)
                .ok_or("the file ends inside a header")?;
            let card = std::str::from_utf8(card).map_err(|_| "a header card is not ASCII")?;
            offset += CARD;
            let keyword = card[..8].trim_end();
            if keyword == "END" {
                break;
            }
            if card.get(8..10) == Some("= ") {
                cards.push((keyword.to_string(), value(&card[10..])));
            }
        }
        let bytes = (offset - start).div_ceil(BLOCK) * BLOCK;
        Ok(Header { cards, bytes })
    }

    fn get(&self, keyword: &str) -> Option<&str> {
        self.cards
            .iter()
            .find(|(k, _)| k == keyword)
            .map(|(_, v)| v.as_str())
    }

    fn integer(&self, keyword: &str) -> Result<usize, String> {
        let text = self
            .get(keyword)
            .ok_or_else(|| format!("no {keyword} in the header"))?;
        text.parse()
            .map_err(|_| format!("{keyword} = {text} is not a count"))
    }
}

/// The value of a card: a quoted string without its quotes and trailing blanks, else the text
/// before a `/` comment, trimmed.
fn value(text: &str) -> String {
    let text = text.trim_start();
    if let Some(quoted) = text.strip_prefix('\'') {
        let end = quoted.find('\'').unwrap_or(quoted.len());
        quoted[..end].trim_end().to_string()
    } else {
        text.split('/').next().unwrap_or("").trim().to_string()
    }
}

/// Bytes of the data of the primary HDU (zero when `NAXIS = 0`), padded to whole blocks.
fn primary_data_bytes(header: &Header) -> Result<usize, String> {
    let axes = header.integer("NAXIS")?;
    if axes == 0 {
        return Ok(0);
    }
    let bitpix: i64 = header
        .get("BITPIX")
        .and_then(|v| v.parse().ok())
        .ok_or("no BITPIX in the primary header")?;
    let mut bytes = usize::try_from(bitpix.unsigned_abs() / 8).map_err(|e| e.to_string())?;
    for axis in 1..=axes {
        bytes *= header.integer(&format!("NAXIS{axis}"))?;
    }
    Ok(bytes.div_ceil(BLOCK) * BLOCK)
}

/// Reads one value of a column from its big-endian bytes.
type Reader = fn(&[u8]) -> f64;

/// A scalar numeric column type: its width in bytes and how to read one value.
fn column_type(form: &str) -> Result<(usize, Reader), String> {
    let code = form.strip_prefix('1').unwrap_or(form);
    let read: (usize, Reader) = match code {
        "D" => (8, |b| f64::from_be_bytes(b.try_into().unwrap_or([0; 8]))),
        "E" => (4, |b| {
            f64::from(f32::from_be_bytes(b.try_into().unwrap_or([0; 4])))
        }),
        "K" => (8, |b| {
            i64::from_be_bytes(b.try_into().unwrap_or([0; 8])) as f64
        }),
        "J" => (4, |b| {
            f64::from(i32::from_be_bytes(b.try_into().unwrap_or([0; 4])))
        }),
        "I" => (2, |b| {
            f64::from(i16::from_be_bytes(b.try_into().unwrap_or([0; 2])))
        }),
        "B" => (1, |b| f64::from(b[0])),
        _ => return Err(format!("column type `{form}` is not a scalar number")),
    };
    Ok(read)
}

/// Width in bytes of a column of any type, to step over it: the repeat count times the width
/// of the type. `P`/`Q` (heap descriptors) and `X` (bits) are counted as FITS defines them.
fn column_width(form: &str) -> Result<usize, String> {
    let digits = form.bytes().take_while(u8::is_ascii_digit).count();
    let repeat: usize = if digits == 0 {
        1
    } else {
        form[..digits]
            .parse()
            .map_err(|_| format!("TFORM `{form}`"))?
    };
    let width = match form[digits..].chars().next() {
        Some('L' | 'B' | 'A') => repeat,
        Some('X') => repeat.div_ceil(8),
        Some('I') => 2 * repeat,
        Some('J' | 'E') => 4 * repeat,
        Some('K' | 'D' | 'C' | 'P') => 8 * repeat,
        Some('M' | 'Q') => 16 * repeat,
        _ => return Err(format!("TFORM `{form}` is not a FITS column type")),
    };
    Ok(width)
}

/// Reads the columns `names` of the binary table in the first extension of `file`, one vector
/// per name, in the order asked.
pub fn read_columns(file: &[u8], names: &[&str]) -> Result<Vec<Vec<f64>>, String> {
    // A FITS file starts with the card `SIMPLE = T`.
    if !file.starts_with(b"SIMPLE  =") {
        return Err("not a FITS file (no SIMPLE = T)".into());
    }
    let primary = Header::read(file, 0)?;
    if primary.get("SIMPLE") != Some("T") {
        return Err("not a FITS file (no SIMPLE = T)".into());
    }
    let start = primary.bytes + primary_data_bytes(&primary)?;
    let table = Header::read(file, start)?;
    if table.get("XTENSION") != Some("BINTABLE") {
        return Err("the first extension is not a binary table".into());
    }
    let row_bytes = table.integer("NAXIS1")?;
    let rows = table.integer("NAXIS2")?;
    let fields = table.integer("TFIELDS")?;
    let data = start + table.bytes;
    if file.len() < data + row_bytes * rows {
        return Err("the file ends inside the table".into());
    }

    // Offset and type of every column, in order.
    let mut columns = Vec::with_capacity(fields);
    let mut offset = 0;
    for index in 1..=fields {
        let form = table
            .get(&format!("TFORM{index}"))
            .ok_or_else(|| format!("no TFORM{index}"))?;
        let name = table.get(&format!("TTYPE{index}")).unwrap_or("");
        columns.push((name.to_string(), form.to_string(), offset));
        offset += column_width(form)?;
    }
    if offset != row_bytes {
        return Err(format!(
            "the columns take {offset} bytes, NAXIS1 says {row_bytes}"
        ));
    }

    names
        .iter()
        .map(|name| {
            let (_, form, offset) = columns
                .iter()
                .find(|(n, _, _)| n.eq_ignore_ascii_case(name))
                .ok_or_else(|| format!("no column `{name}` in the table"))?;
            let (width, read) = column_type(form)?;
            Ok((0..rows)
                .map(|row| {
                    let at = data + row * row_bytes + offset;
                    read(&file[at..at + width])
                })
                .collect())
        })
        .collect()
}
