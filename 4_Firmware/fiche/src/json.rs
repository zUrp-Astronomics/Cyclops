//! The JSON of a fiche: a strict reader (RFC 8259, no duplicate key, keys kept in their order,
//! numbers kept as their text) and the canonical writer of § 10.3 (keys in the order they are
//! given, no whitespace, numbers in their shortest form that reads back exactly, one escaping of
//! strings).

use std::fmt::Write as _;

/// A JSON value. A number keeps its text: whether it is an integer is read from it, and a real is
/// parsed only where a real is expected.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Why a text is not a JSON document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ParseError {
    pub offset: usize,
    pub what: &'static str,
}

/// The deepest nesting read. The deepest of a fiche is about seven; a document that nests deeper
/// is not one, and the bound keeps the reader's stack bounded.
const MAX_DEPTH: usize = 64;

/// Reads one JSON document, the whole text. UTF-8 without a BOM (a BOM is not JSON whitespace).
pub(crate) fn parse(bytes: &[u8]) -> Result<Json, ParseError> {
    let text = std::str::from_utf8(bytes).map_err(|e| ParseError {
        offset: e.valid_up_to(),
        what: "not UTF-8",
    })?;
    let mut p = Parser {
        s: text.as_bytes(),
        i: 0,
        depth: 0,
    };
    p.ws();
    let value = p.value()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(p.err("content after the document"));
    }
    Ok(value)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    depth: usize,
}

impl Parser<'_> {
    fn err(&self, what: &'static str) -> ParseError {
        ParseError {
            offset: self.i,
            what,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.i += 1;
        }
    }

    fn expect(&mut self, b: u8, what: &'static str) -> Result<(), ParseError> {
        if self.peek() == Some(b) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.err(what))
        }
    }

    fn value(&mut self) -> Result<Json, ParseError> {
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Json::String(self.string()?)),
            Some(b't') => self.literal(b"true", Json::Bool(true)),
            Some(b'f') => self.literal(b"false", Json::Bool(false)),
            Some(b'n') => self.literal(b"null", Json::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(self.err("unexpected character")),
            None => Err(self.err("unexpected end")),
        }
    }

    fn literal(&mut self, word: &[u8], value: Json) -> Result<Json, ParseError> {
        if self.s[self.i..].starts_with(word) {
            self.i += word.len();
            Ok(value)
        } else {
            Err(self.err("unknown literal"))
        }
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err(self.err("nested too deep"))
        } else {
            Ok(())
        }
    }

    fn object(&mut self) -> Result<Json, ParseError> {
        self.enter()?;
        self.i += 1;
        let mut entries: Vec<(String, Json)> = Vec::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            self.depth -= 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("a key expected"));
            }
            let at = self.i;
            let key = self.string()?;
            if entries.iter().any(|(k, _)| *k == key) {
                return Err(ParseError {
                    offset: at,
                    what: "a key twice in one object",
                });
            }
            self.ws();
            self.expect(b':', "':' expected")?;
            self.ws();
            let value = self.value()?;
            entries.push((key, value));
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    break;
                }
                _ => return Err(self.err("',' or '}' expected")),
            }
        }
        self.depth -= 1;
        Ok(Json::Object(entries))
    }

    fn array(&mut self) -> Result<Json, ParseError> {
        self.enter()?;
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            self.depth -= 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    break;
                }
                _ => return Err(self.err("',' or ']' expected")),
            }
        }
        self.depth -= 1;
        Ok(Json::Array(items))
    }

    fn hex4(&mut self) -> Result<u32, ParseError> {
        let mut v = 0u32;
        for _ in 0..4 {
            let d = match self.peek() {
                Some(c @ b'0'..=b'9') => c - b'0',
                Some(c @ b'a'..=b'f') => c - b'a' + 10,
                Some(c @ b'A'..=b'F') => c - b'A' + 10,
                _ => return Err(self.err("four hexadecimal digits expected")),
            };
            v = v * 16 + u32::from(d);
            self.i += 1;
        }
        Ok(v)
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.err("unterminated string")),
                Some(b'"') => {
                    self.i += 1;
                    break;
                }
                Some(b'\\') => {
                    self.i += 1;
                    let c = match self.peek() {
                        Some(b'"') => '"',
                        Some(b'\\') => '\\',
                        Some(b'/') => '/',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'n') => '\n',
                        Some(b'r') => '\r',
                        Some(b't') => '\t',
                        Some(b'u') => {
                            self.i += 1;
                            let hi = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&hi) {
                                if !self.s[self.i..].starts_with(b"\\u") {
                                    return Err(self.err("a lone surrogate"));
                                }
                                self.i += 2;
                                let lo = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return Err(self.err("a lone surrogate"));
                                }
                                0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                            } else if (0xDC00..0xE000).contains(&hi) {
                                return Err(self.err("a lone surrogate"));
                            } else {
                                hi
                            };
                            let c =
                                char::from_u32(code).ok_or_else(|| self.err("not a character"))?;
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                            continue;
                        }
                        _ => return Err(self.err("unknown escape")),
                    };
                    self.i += 1;
                    out.push(c as u8);
                }
                Some(c) if c < 0x20 => return Err(self.err("a control character in a string")),
                Some(c) => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
        // The input is UTF-8 and the escapes are encoded as such: the bytes are UTF-8.
        String::from_utf8(out).map_err(|_| self.err("not UTF-8"))
    }

    fn digits(&mut self) -> usize {
        let start = self.i;
        while let Some(b'0'..=b'9') = self.peek() {
            self.i += 1;
        }
        self.i - start
    }

    fn number(&mut self) -> Result<Json, ParseError> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        match self.peek() {
            Some(b'0') => self.i += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(self.err("a digit expected")),
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            if self.digits() == 0 {
                return Err(self.err("a digit expected after '.'"));
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.i += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.i += 1;
            }
            if self.digits() == 0 {
                return Err(self.err("a digit expected in the exponent"));
            }
        }
        // ASCII only: the slice is a str.
        let text =
            std::str::from_utf8(&self.s[start..self.i]).map_err(|_| self.err("not UTF-8"))?;
        Ok(Json::Number(text.to_owned()))
    }
}

/// The value of a number's text, as the closest `f64` (infinite when it is out of range: the
/// caller refuses it, § 2, rule 3).
pub(crate) fn real_of(text: &str) -> f64 {
    // The text is a JSON number, which Rust's parser reads, correctly rounded.
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// The value of a number's text if it is an integer token (no fraction, no exponent) that fits.
pub(crate) fn unsigned_of(text: &str) -> Option<u64> {
    if text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E' | b'-')) {
        return None;
    }
    text.parse::<u64>().ok()
}

/// The same for a signed integer.
pub(crate) fn signed_of(text: &str) -> Option<i64> {
    if text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
        return None;
    }
    text.parse::<i64>().ok()
}

/// The text of a real in its shortest form that reads back exactly (§ 10.3): the fewest
/// significant digits that round-trip (Rust's shortest representation), laid out in the shortest
/// of the plain form and the exponent forms; on a tie, the plain form, then the exponent form with
/// the fewest digits before the point. `None` for a number that is not finite (§ 2, rule 3).
pub(crate) fn real_text(x: f64) -> Option<String> {
    if !x.is_finite() {
        return None;
    }
    let sci = format!("{x:e}");
    let (mantissa, exp) = sci.split_once('e')?;
    let exp: i64 = exp.parse().ok()?;
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(m) => (true, m),
        None => (false, mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let n = digits.len() as i64;

    let plain = if exp >= n - 1 {
        let mut s = digits.clone();
        s.extend(std::iter::repeat_n('0', (exp - (n - 1)) as usize));
        s
    } else if exp >= 0 {
        let cut = (exp + 1) as usize;
        format!("{}.{}", &digits[..cut], &digits[cut..])
    } else {
        let mut s = String::from("0.");
        s.extend(std::iter::repeat_n('0', (-exp - 1) as usize));
        s.push_str(&digits);
        s
    };
    let mut best = plain;
    for k in 1..=digits.len() {
        let mut s = String::from(&digits[..k]);
        if k < digits.len() {
            s.push('.');
            s.push_str(&digits[k..]);
        }
        let _ = write!(s, "e{}", exp - (k as i64 - 1));
        if s.len() < best.len() {
            best = s;
        }
    }
    Some(if negative { format!("-{best}") } else { best })
}

/// Writes `value` in the canonical form: no whitespace, the keys in their order, a number as its
/// text.
pub(crate) fn write(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Number(text) => out.push_str(text),
        Json::String(s) => write_string(s, out),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Json::Object(entries) => {
            out.push('{');
            for (i, (key, item)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write(item, out);
            }
            out.push('}');
        }
    }
}

/// One escaping: `"` and `\` escaped, the control characters as their short escape or `\u00xx`
/// (lowercase), every other character as itself, in UTF-8.
fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Result<Json, ParseError> {
        parse(s.as_bytes())
    }

    #[test]
    fn the_reader_refuses_what_is_not_one_json_document() {
        for bad in [
            "",
            "{",
            "{\"a\":1,}",
            "[1,]",
            "{\"a\":1,\"a\":2}",
            "01",
            "1.",
            ".5",
            "1e",
            "+1",
            "\"\\x\"",
            "\"\u{1}\"",
            "\"\\ud800\"",
            "\"\\udc00\"",
            "\"\\ud800\\u0041\"",
            "nul",
            "{} {}",
            "\u{feff}{}",
            "NaN",
            "Infinity",
        ] {
            assert!(text(bad).is_err(), "{bad:?} was read");
        }
        assert!(parse(&[b'"', 0xff, b'"']).is_err());
        let deep = "[".repeat(MAX_DEPTH + 1) + &"]".repeat(MAX_DEPTH + 1);
        assert!(text(&deep).is_err());
        let ok = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
        assert!(text(&ok).is_ok());
    }

    #[test]
    fn the_reader_reads_strings_numbers_and_keeps_the_order_of_keys() {
        let v = text(
            " {\"b\" : [true,false,null, -0.5e+3 ,\"\\u00e9\\ud83d\\ude00\\n\\/\"], \"a\":{}} ",
        )
        .unwrap();
        assert_eq!(
            v,
            Json::Object(vec![
                (
                    "b".into(),
                    Json::Array(vec![
                        Json::Bool(true),
                        Json::Bool(false),
                        Json::Null,
                        Json::Number("-0.5e+3".into()),
                        Json::String("é😀\n/".into()),
                    ])
                ),
                ("a".into(), Json::Object(vec![])),
            ])
        );
    }

    #[test]
    fn siblings_are_not_nesting() {
        let many = format!("[{}0]", "{},[],{\"a\":[1,{}]},".repeat(200));
        assert!(text(&many).is_ok());
        let deep_in_siblings = format!(
            "[{}{}{}]",
            "{},".repeat(100),
            "[".repeat(MAX_DEPTH - 1),
            "]".repeat(MAX_DEPTH - 1)
        );
        assert!(text(&deep_in_siblings).is_ok());
    }

    #[test]
    fn escapes_read_in_either_case() {
        assert_eq!(
            text("\"\\u00C9\\u00e9\\uD83D\\uDE00\\u004a\"").unwrap(),
            Json::String("Éé😀J".into())
        );
    }

    #[test]
    fn integers_are_integer_tokens() {
        assert_eq!(unsigned_of("734003200"), Some(734_003_200));
        assert_eq!(unsigned_of("300.0"), None);
        assert_eq!(unsigned_of("3e2"), None);
        assert_eq!(unsigned_of("-1"), None);
        assert_eq!(unsigned_of("18446744073709551616"), None);
        assert_eq!(signed_of("-1"), Some(-1));
        assert_eq!(signed_of("1.0"), None);
        assert!(real_of("1e999").is_infinite());
    }

    #[test]
    fn a_real_is_written_in_its_shortest_form() {
        for (x, s) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (300.0, "300"),
            (4.0, "4"),
            (50.0, "50"),
            (0.25, "0.25"),
            (0.002, "2e-3"),
            (2.424068e-6, "2.424068e-6"),
            (1.5e-5, "15e-6"),
            (720000.0, "72e4"),
            (100000.0, "1e5"),
            (30000.0, "3e4"),
            (18.333, "18.333"),
            (-1.37, "-1.37"),
            (720.0004, "720.0004"),
            (1e300, "1e300"),
            (123456.0, "123456"),
            (0.1 + 0.2, "0.30000000000000004"),
            (5e-324, "5e-324"),
            // No point: one character fewer than 1.7976931348623157e308.
            (f64::MAX, "17976931348623157e292"),
        ] {
            assert_eq!(real_text(x).as_deref(), Some(s), "{x:e}");
        }
        assert_eq!(real_text(f64::NAN), None);
        assert_eq!(real_text(f64::INFINITY), None);
        assert_eq!(real_text(f64::NEG_INFINITY), None);
    }

    #[test]
    fn every_real_reads_back_exactly_and_is_no_longer_than_rusts_own_forms() {
        // A fixed generator: the same values at every run.
        let mut state = 0x2545_f491_4f6c_dd1du64;
        for i in 0..200_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let x = if i % 2 == 0 {
                f64::from_bits(state)
            } else {
                // Values of the sizes a fiche holds.
                (state >> 11) as f64 / (1u64 << 53) as f64 * 10f64.powi((i % 30) - 15)
            };
            if !x.is_finite() {
                continue;
            }
            let s = real_text(x).unwrap();
            assert_eq!(real_of(&s).to_bits(), x.to_bits(), "{s}");
            assert!(s.len() <= format!("{x}").len(), "{s} longer than {x}");
            assert!(s.len() <= format!("{x:e}").len(), "{s} longer than {x:e}");
            assert!(text(&s).is_ok(), "{s} is not JSON");
        }
    }

    #[test]
    fn the_writer_escapes_once_and_reads_back() {
        let v = Json::Object(vec![(
            "k\"\\".into(),
            Json::String("a \u{1}\u{1f}\t\n\r\u{8}\u{c}é\u{7f}\u{2028}😀/".into()),
        )]);
        let mut out = String::new();
        write(&v, &mut out);
        assert_eq!(
            out,
            "{\"k\\\"\\\\\":\"a \\u0001\\u001f\\t\\n\\r\\b\\fé\u{7f}\u{2028}😀/\"}"
        );
        assert_eq!(text(&out).unwrap(), v);
    }
}
