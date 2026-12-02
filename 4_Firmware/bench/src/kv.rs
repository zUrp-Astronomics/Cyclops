// SOURCE: cyclops — 4_Firmware/bench/src/kv.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! The `key=value` lines that `cyclops-solve` prints and that the image's manifests are written
//! in: fields separated by spaces, a value either a bare word or a double-quoted string that may
//! hold spaces (`reason="too few stars to solve (0 extracted)"`). A word without `=` (the
//! `params` that starts a line of `cyclops-solve`) is a field with an empty value.

/// The fields of one line, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fields(Vec<(String, String)>);

/// Whether a `"` followed by `after` closes a quoted value: the line ends there, or another
/// `key=` field follows.
fn closes(after: &str) -> bool {
    if after.trim().is_empty() {
        return true;
    }
    let Some(next) = after.strip_prefix(' ') else {
        return false;
    };
    next.trim_start()
        .split(' ')
        .next()
        .unwrap_or("")
        .contains('=')
}

impl Fields {
    /// Splits a line into its fields. A quoted value ends at the first `"` that is followed by
    /// the end of the line or by another field (` key=`), so that a quote inside a reason does
    /// not cut it.
    pub fn parse(line: &str) -> Fields {
        let mut fields = Vec::new();
        let mut rest = line.trim();
        while !rest.is_empty() {
            let word_end = rest.find([' ', '=']).unwrap_or(rest.len());
            let key = &rest[..word_end];
            rest = &rest[word_end..];
            let value = if let Some(after) = rest.strip_prefix('=') {
                if let Some(quoted) = after.strip_prefix('"') {
                    let end = quoted
                        .match_indices('"')
                        .map(|(at, _)| at)
                        .find(|&at| closes(&quoted[at + 1..]))
                        .unwrap_or(quoted.len());
                    let value = &quoted[..end];
                    rest = quoted.get(end + 1..).unwrap_or("");
                    value
                } else {
                    let end = after.find(' ').unwrap_or(after.len());
                    rest = &after[end..];
                    &after[..end]
                }
            } else {
                ""
            };
            fields.push((key.to_owned(), value.to_owned()));
            rest = rest.trim_start();
        }
        Fields(fields)
    }

    /// The value of the first field named `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// The value of `key` as a number; `None` when it is absent or not a number (`none`).
    pub fn number(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(|value| value.parse().ok())
    }

    /// Whether the line has a field named `key`.
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

/// A value written so that [`Fields::parse`] reads it back: bare when it is a non-empty word,
/// quoted otherwise.
pub fn quote(value: &str) -> String {
    if !value.is_empty() && !value.contains([' ', '"', '=']) {
        value.to_owned()
    } else {
        format!("\"{value}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solve_line_is_read_field_by_field() {
        let fields = Fields::parse(
            "frame=a.cyraw sensor_timestamp_ns=12 stars=0 extraction_ms=1.5 solve_ms=none total_ms=1.5 result=too-few-stars reason=\"too few stars to solve (0 extracted)\"",
        );
        assert_eq!(fields.get("frame"), Some("a.cyraw"));
        assert_eq!(fields.number("extraction_ms"), Some(1.5));
        assert_eq!(fields.get("solve_ms"), Some("none"));
        assert_eq!(fields.number("solve_ms"), None);
        assert_eq!(fields.get("result"), Some("too-few-stars"));
        assert_eq!(
            fields.get("reason"),
            Some("too few stars to solve (0 extracted)")
        );
    }

    #[test]
    fn a_word_without_value_is_a_field() {
        let fields = Fields::parse("params match_threshold=1e-5 fov_deg=22.2");
        assert!(fields.has("params"));
        assert_eq!(fields.get("params"), Some(""));
        assert_eq!(fields.number("fov_deg"), Some(22.2));
    }

    #[test]
    fn a_quote_inside_a_quoted_value_does_not_end_it() {
        let fields = Fields::parse("reason=\"a \"b\" c\" next=1");
        assert_eq!(fields.get("reason"), Some("a \"b\" c"));
        assert_eq!(fields.get("next"), Some("1"));
    }

    #[test]
    fn empty_and_unterminated_quotes() {
        let fields = Fields::parse("a=\"\" b=\"open");
        assert_eq!(fields.get("a"), Some(""));
        assert_eq!(fields.get("b"), Some("open"));
    }

    #[test]
    fn quote_round_trips() {
        for value in ["word", "", "two words", "-C target-cpu=cortex-a53"] {
            let line = format!("k={} z=1", quote(value));
            let fields = Fields::parse(&line);
            assert_eq!(fields.get("k"), Some(value), "{line}");
            assert_eq!(fields.get("z"), Some("1"), "{line}");
        }
    }
}
