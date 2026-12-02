// SOURCE: cyclops — 4_Firmware/bench/src/phd2/json.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! The JSON PHD2's server speaks (one value per line), read and written without a dependency:
//! the crate has none, on purpose (`Cargo.toml`). It reads what RFC 8259 allows, and, beside it,
//! the bare words `nan`, `inf`, `-nan`, `-inf` (any case) as numbers: PHD2 formats its doubles with
//! printf's `%g` and `%.*f` (`NV(name, double)`, `src/event_server.cpp:209-210` at v2.6.14), which
//! print those for a value that is not finite.

use std::fmt;

/// A JSON value. An object keeps its members in order, duplicates included.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// The first member named `key`, when this is an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    /// An object of `members`, in that order.
    pub fn object<'a>(members: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
        Value::Object(
            members
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        )
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::String(s.to_owned())
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Value {
        Value::Number(n)
    }
}

impl From<i64> for Value {
    fn from(n: i64) -> Value {
        Value::Number(n as f64)
    }
}

fn write_string(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in s.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            c if (c as u32) < 0x20 => write!(f, "\\u{:04x}", c as u32)?,
            c => write!(f, "{c}")?,
        }
    }
    f.write_str("\"")
}

/// Compact JSON. A number that is a whole value within 2^53 is written without a fraction (`5`,
/// not `5.0`): PHD2 checks the type of some parameters (`JSON_INT` for an exposure, a profile id).
/// A number that is not finite is written `null`, as JSON has no other word for it.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.write_str("null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Number(n) if !n.is_finite() => f.write_str("null"),
            Value::Number(n) if n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15 => {
                write!(f, "{}", *n as i64)
            }
            Value::Number(n) => write!(f, "{n}"),
            Value::String(s) => write_string(f, s),
            Value::Array(items) => {
                f.write_str("[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_str("]")
            }
            Value::Object(members) => {
                f.write_str("{")?;
                for (i, (key, value)) in members.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write_string(f, key)?;
                    write!(f, ":{value}")?;
                }
                f.write_str("}")
            }
        }
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn error(&self, what: &str) -> String {
        format!("{what} at byte {}", self.at)
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len();
    }

    fn eat(&mut self, word: &str) -> bool {
        if self.rest().starts_with(word) {
            self.at += word.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > 64 {
            return Err(self.error("nested too deep"));
        }
        self.skip_space();
        let Some(c) = self.rest().chars().next() else {
            return Err(self.error("a value is missing"));
        };
        match c {
            '{' => self.object(depth),
            '[' => self.array(depth),
            '"' => self.string().map(Value::String),
            't' if self.eat("true") => Ok(Value::Bool(true)),
            'f' if self.eat("false") => Ok(Value::Bool(false)),
            'n' if self.eat("null") => Ok(Value::Null),
            _ => self.number(),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut members = Vec::new();
        self.skip_space();
        if self.eat("}") {
            return Ok(Value::Object(members));
        }
        loop {
            self.skip_space();
            if !self.rest().starts_with('"') {
                return Err(self.error("a member's name is missing"));
            }
            let key = self.string()?;
            self.skip_space();
            if !self.eat(":") {
                return Err(self.error("':' is missing"));
            }
            let value = self.value(depth + 1)?;
            members.push((key, value));
            self.skip_space();
            if self.eat(",") {
                continue;
            }
            if self.eat("}") {
                return Ok(Value::Object(members));
            }
            return Err(self.error("',' or '}' is missing"));
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.skip_space();
        if self.eat("]") {
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.skip_space();
            if self.eat(",") {
                continue;
            }
            if self.eat("]") {
                return Ok(Value::Array(items));
            }
            return Err(self.error("',' or ']' is missing"));
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .rest()
            .get(..4)
            .ok_or_else(|| self.error("a \\u escape is cut"))?;
        let code = u32::from_str_radix(digits, 16).map_err(|_| self.error("a bad \\u escape"))?;
        self.at += 4;
        Ok(code)
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.rest().chars().next() else {
                return Err(self.error("a string is not closed"));
            };
            self.at += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(e) = self.rest().chars().next() else {
                        return Err(self.error("an escape is cut"));
                    };
                    self.at += e.len_utf8();
                    match e {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let high = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&high) && self.eat("\\u") {
                                let low = self.hex4()?;
                                0x10000
                                    + ((high - 0xD800) << 10)
                                    + (low.wrapping_sub(0xDC00) & 0x3FF)
                            } else {
                                high
                            };
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        _ => return Err(self.error("an unknown escape")),
                    }
                }
                c => out.push(c),
            }
        }
    }

    fn number(&mut self) -> Result<Value, String> {
        let rest = self.rest();
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
            .unwrap_or(rest.len());
        let word = &rest[..end];
        let lower = word.to_ascii_lowercase();
        let number = match lower.trim_start_matches(['-', '+']) {
            "nan" => f64::NAN,
            "inf" | "infinity" => {
                if lower.starts_with('-') {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }
            }
            _ => word
                .parse::<f64>()
                .ok()
                .filter(|_| !word.is_empty() && !word.starts_with('+'))
                .ok_or_else(|| self.error(&format!("'{word}' is not a value")))?,
        };
        self.at += end;
        Ok(Value::Number(number))
    }
}

/// Parses one JSON value, which may be surrounded by white space and nothing else.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut parser = Parser { text, at: 0 };
    let value = parser.value(0)?;
    parser.skip_space();
    if parser.at != text.len() {
        return Err(parser.error("text after the value"));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_of_phd2_is_read() {
        let line = r#"{"Event":"GuideStep","Timestamp":1729250000.125,"Host":"cyclops-phd2","Inst":1,"Frame":12,"Time":13.004,"Mount":"On Camera","dx":-0.123,"dy":0.5,"RADuration":120,"RADirection":"West","StarMass":12345,"SNR":nan,"HFD":2.31,"AvgDist":0.4,"RALimited":true}"#;
        let v = parse(line).unwrap();
        assert_eq!(v.get("Event").and_then(Value::as_str), Some("GuideStep"));
        assert_eq!(
            v.get("Timestamp").and_then(Value::as_f64),
            Some(1729250000.125)
        );
        assert_eq!(v.get("Frame").and_then(Value::as_f64), Some(12.0));
        assert!(v.get("SNR").and_then(Value::as_f64).unwrap().is_nan());
        assert_eq!(v.get("RALimited").and_then(Value::as_bool), Some(true));
        assert_eq!(v.get("nothing"), None);
    }

    #[test]
    fn a_response_with_nesting_is_read() {
        let v = parse(r#" {"jsonrpc":"2.0","result":{"camera":{"name":"Simulator","connected":false},"sizes":[752,580],"e":[],"o":{}},"id":3} "#).unwrap();
        let camera = v.get("result").and_then(|r| r.get("camera")).unwrap();
        assert_eq!(
            camera.get("name").and_then(Value::as_str),
            Some("Simulator")
        );
        assert_eq!(
            camera.get("connected").and_then(Value::as_bool),
            Some(false)
        );
        let sizes = v
            .get("result")
            .and_then(|r| r.get("sizes"))
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(sizes, &[Value::Number(752.0), Value::Number(580.0)]);
    }

    #[test]
    fn strings_and_escapes_round_trip() {
        let original = Value::object([
            ("a", Value::from("quote \" back \\ slash / tab\t nl\n é ☆")),
            ("ctl", Value::from("\u{1}")),
        ]);
        let text = original.to_string();
        assert_eq!(parse(&text).unwrap(), original);
        assert_eq!(parse(r#""é😀\/""#).unwrap(), Value::from("é😀/"));
    }

    #[test]
    fn numbers_are_written_as_phd2_types_them() {
        let v = Value::object([
            ("int", Value::from(1000_i64)),
            ("float", Value::from(1.5)),
            ("neg", Value::from(-2.0)),
            ("nan", Value::from(f64::NAN)),
            ("list", Value::Array(vec![Value::Null, Value::from(true)])),
        ]);
        assert_eq!(
            v.to_string(),
            r#"{"int":1000,"float":1.5,"neg":-2,"nan":null,"list":[null,true]}"#
        );
        assert_eq!(parse("-1.5e3").unwrap(), Value::Number(-1500.0));
        assert_eq!(parse("-inf").unwrap(), Value::Number(f64::NEG_INFINITY));
    }

    #[test]
    fn what_is_not_json_is_refused() {
        for bad in [
            "",
            "{",
            "[1,",
            r#"{"a" 1}"#,
            r#"{"a":1,}"#,
            "tru",
            "+1",
            "1 2",
            r#""open"#,
            r#""\x""#,
            "{1:2}",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} was accepted");
        }
        let deep = "[".repeat(100) + &"]".repeat(100);
        assert!(parse(&deep).is_err());
    }
}
