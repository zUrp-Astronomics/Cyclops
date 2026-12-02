// SOURCE: cyclops — 4_Firmware/record/src/name.rs, the name of a source or a kind
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! A record's source and kind: [`Name`], and why a text is not one, [`NameError`]. Public at the
//! crate's root only (`cyclops_record::Name`); the bytes of a header field are `format`'s.

use crate::format::NAME_MAX;
use std::fmt;

/// A source or a kind: 1 to 16 bytes of printable ASCII, no space (0x21 to 0x7E).
///
/// Names compare as their bytes do; that order is the second key of the merge.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name {
    // Zero-padded: since a name holds no zero byte, comparing the padded arrays is comparing the
    // names.
    bytes: [u8; NAME_MAX],
}

impl Name {
    /// The name `s`, or why it cannot be one.
    pub fn new(s: &str) -> Result<Name, NameError> {
        let b = s.as_bytes();
        if b.is_empty() {
            return Err(NameError::Empty);
        }
        if b.len() > NAME_MAX {
            return Err(NameError::TooLong { len: b.len() });
        }
        if let Some(&c) = b.iter().find(|c| !c.is_ascii_graphic()) {
            return Err(NameError::Byte { byte: c });
        }
        let mut bytes = [0u8; NAME_MAX];
        bytes[..b.len()].copy_from_slice(b);
        Ok(Name { bytes })
    }

    /// The name stored in a header field, if the field holds one.
    pub(crate) fn from_field(field: &[u8; NAME_MAX]) -> Option<Name> {
        let len = field.iter().position(|&c| c == 0).unwrap_or(NAME_MAX);
        let ok = len > 0
            && field[..len].iter().all(u8::is_ascii_graphic)
            && field[len..].iter().all(|&c| c == 0);
        ok.then_some(Name { bytes: *field })
    }

    /// The name as a header field holds it, padded with zeros.
    pub(crate) fn field(&self) -> &[u8; NAME_MAX] {
        &self.bytes
    }

    /// The name, as text.
    pub fn as_str(&self) -> &str {
        let len = self.bytes.iter().position(|&c| c == 0).unwrap_or(NAME_MAX);
        // Built only from printable ASCII (`new`, `from_field`): always UTF-8.
        std::str::from_utf8(&self.bytes[..len]).unwrap_or_default()
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a text is not a [`Name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong {
        len: usize,
    },
    /// A byte outside 0x21..=0x7E.
    Byte {
        byte: u8,
    },
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameError::Empty => write!(f, "empty name"),
            NameError::TooLong { len } => write!(f, "name of {len} bytes, {NAME_MAX} at most"),
            NameError::Byte { byte } => {
                write!(f, "byte 0x{byte:02x} in a name (0x21 to 0x7e only)")
            }
        }
    }
}

impl std::error::Error for NameError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_accept_printable_ascii_up_to_sixteen_bytes() {
        assert_eq!(Name::new("liaison").unwrap().as_str(), "liaison");
        assert_eq!(
            Name::new("0123456789abcdef").unwrap().as_str(),
            "0123456789abcdef"
        );
        assert_eq!(Name::new(""), Err(NameError::Empty));
        assert_eq!(
            Name::new("0123456789abcdefg"),
            Err(NameError::TooLong { len: 17 })
        );
        assert_eq!(Name::new("a b"), Err(NameError::Byte { byte: b' ' }));
        assert_eq!(Name::new("é"), Err(NameError::Byte { byte: 0xC3 }));
    }

    #[test]
    fn names_order_as_their_text() {
        let n = |s| Name::new(s).unwrap();
        assert!(n("ab") < n("abc"));
        assert!(n("abc") < n("abd"));
        assert!(n("B") < n("a"));
    }

    #[test]
    fn a_field_is_a_name_only_if_zero_padded_after_printable_bytes() {
        let mut f = [0u8; NAME_MAX];
        assert_eq!(Name::from_field(&f), None);
        f[0] = b'a';
        assert_eq!(
            Name::from_field(&f).map(|n| n.as_str().to_owned()),
            Some("a".into())
        );
        f[2] = b'b';
        assert_eq!(Name::from_field(&f), None);
        let full = *b"0123456789abcdef";
        assert!(Name::from_field(&full).is_some());
    }
}
