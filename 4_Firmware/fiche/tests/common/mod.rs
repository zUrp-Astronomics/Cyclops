//! What the tests share: the contract's example, taken from the contract itself (§ 12), and ways
//! to make faulty variants of it.

#![allow(dead_code)]

use cyclops_fiche::{Reason, Refusal, Rule, decode};
use serde_json::Value;
use std::path::PathBuf;

/// The contract: `7_Docs/contrat-fiche.md`, or the file `CYCLOPS_FICHE_CONTRACT` names (a
/// mutation run plays the tests in a copy of `4_Firmware/` alone, README.md, "Tests").
pub fn contract() -> PathBuf {
    std::env::var_os("CYCLOPS_FICHE_CONTRACT").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../7_Docs/contrat-fiche.md"
            ))
        },
        PathBuf::from,
    )
}

/// The example of § 12, as the contract writes it: the first ```json block of its section. If the
/// example and the code part, these tests break.
pub fn example_text() -> String {
    let text = std::fs::read_to_string(contract()).expect("the contract");
    let start = text.find("\n## 12. ").expect("its § 12");
    let section = &text[start..];
    let end = section[1..].find("\n## ").map_or(section.len(), |e| e + 1);
    let section = &section[..end];
    let open = section.find("```json\n").expect("a json block in § 12") + "```json\n".len();
    let close = open + section[open..].find("\n```").expect("its end");
    section[open..close].to_owned()
}

pub fn example() -> Value {
    serde_json::from_str(&example_text()).expect("the example is JSON")
}

pub fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}

/// The term `id` of `v`.
pub fn term<'a>(v: &'a mut Value, id: &str) -> &'a mut Value {
    v["terms"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no term {id}"))
}

/// Sets the value at `path` (a JSON pointer), adding its last key, or its last item, if it is not
/// there.
pub fn set(v: &mut Value, path: &str, value: Value) {
    match v.pointer_mut(path) {
        Some(slot) => *slot = value,
        None => {
            let (parent, key) = path.rsplit_once('/').unwrap();
            match v.pointer_mut(parent).unwrap_or_else(|| panic!("{path}")) {
                // One past the end of a list: added at its end.
                Value::Array(items) => {
                    assert_eq!(key.parse::<usize>().ok(), Some(items.len()), "{path}");
                    items.push(value);
                }
                parent => parent[key] = value,
            }
        }
    }
}

/// Takes the term `id` out of `v`.
pub fn remove_term(v: &mut Value, id: &str) {
    let terms = v["terms"].as_array_mut().unwrap();
    let before = terms.len();
    terms.retain(|t| t["id"] != id);
    assert_eq!(terms.len(), before - 1, "no term {id}");
}

/// The refusal of `v`, which must be refused.
pub fn refusal(v: &Value) -> Refusal {
    match decode(&bytes(v)) {
        Ok(_) => panic!("read where it should be refused"),
        Err(r) => r,
    }
}

/// `v` is refused as invalid, for `rule`.
pub fn refused_for(v: &Value, rule: Rule) -> Refusal {
    let r = refusal(v);
    assert_eq!(r.reason, Reason::Invalid, "{r}");
    assert_eq!(r.rule, Some(rule), "{r}");
    assert_eq!(r.reason.as_str(), "fiche_invalid");
    r
}

/// A directory of its own for a test, empty.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cyclops-fiche-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
