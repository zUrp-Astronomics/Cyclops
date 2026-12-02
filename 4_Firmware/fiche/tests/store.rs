//! The store on the disk (§ 11): its tree, its writes, its reads and their reasons. The power cut
//! at every step is played on a model of the disk, in `src/store.rs`.

mod common;

use common::*;
use cyclops_fiche::*;
use std::fs;
use std::path::Path;

fn fiche() -> Fiche {
    decode(example_text().as_bytes()).unwrap().fiche
}

fn mount() -> MountId {
    MountId::new("eq6-validation").unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_version_and_its_pointer_are_written_in_the_tree_of_the_contract() {
    let dir = temp_dir("tree");
    let f = fiche();
    let written = write(&dir, &f).unwrap();
    assert!(written.created && written.pointed);
    let bytes = encode(&f).unwrap();
    assert_eq!(written.sha256, Sha256::of(&bytes));

    let mount_dir = dir.join("eq6-validation");
    assert_eq!(names(&mount_dir), ["current.json", "versions"]);
    let version = format!("{}.json", written.sha256);
    assert_eq!(
        names(&mount_dir.join("versions")),
        std::slice::from_ref(&version)
    );
    assert_eq!(
        fs::read(mount_dir.join("versions").join(&version)).unwrap(),
        bytes
    );
    assert_eq!(
        fs::read_to_string(mount_dir.join("current.json")).unwrap(),
        format!(
            "{{\"format\":\"cyclops-fiche-current\",\"format_version\":\"1.0\",\"sha256\":\"{}\"}}",
            written.sha256
        )
    );

    let (sha, reading) = read_current(&dir, &mount()).unwrap();
    assert_eq!(sha, written.sha256);
    assert_eq!(reading.fiche, f);

    // A second version: the first stays, the pointer moves.
    let mut g = f.clone();
    g.lineage.algorithm.version = "0.2.0".into();
    g.lineage.parent = Parent::Version {
        sha256: sha.clone(),
    };
    let second = write(&dir, &g).unwrap();
    assert!(second.created && second.pointed);
    assert_eq!(names(&mount_dir.join("versions")).len(), 2);
    assert_eq!(read_current(&dir, &mount()).unwrap().0, second.sha256);
}

#[test]
fn a_reanalysis_of_the_same_inputs_creates_no_new_version() {
    let dir = temp_dir("again");
    let f = fiche();
    let first = write(&dir, &f).unwrap();
    let versions = dir.join("eq6-validation").join("versions");
    let version = versions.join(format!("{}.json", first.sha256));
    let pointer = dir.join("eq6-validation").join("current.json");
    let modified = |p: &Path| fs::metadata(p).unwrap().modified().unwrap();
    let (version_at, pointer_at) = (modified(&version), modified(&pointer));

    // The same inputs, given in another order: the same bytes, nothing new.
    let mut again = f.clone();
    again.terms.reverse();
    let second = write(&dir, &again).unwrap();
    assert_eq!(second.sha256, first.sha256);
    assert!(!second.created && !second.pointed);
    assert_eq!(names(&versions).len(), 1);
    assert_eq!(modified(&version), version_at);
    assert_eq!(modified(&pointer), pointer_at);

    // An identical pass after another version: no new file; the pointer comes back to it.
    let mut g = f.clone();
    g.lineage.algorithm.version = "0.2.0".into();
    write(&dir, &g).unwrap();
    let third = write(&dir, &f).unwrap();
    assert!(!third.created && third.pointed);
    assert_eq!(names(&versions).len(), 2);
    assert_eq!(read_current(&dir, &mount()).unwrap().0, first.sha256);
}

#[test]
fn a_temporary_file_left_by_an_interrupted_write_is_removed_by_the_next() {
    let dir = temp_dir("tmp");
    let f = fiche();
    write(&dir, &f).unwrap();
    let mount_dir = dir.join("eq6-validation");
    let left = mount_dir
        .join("versions")
        .join(format!(".{}.json.tmp", "0".repeat(64)));
    fs::write(&left, b"{\"format\":").unwrap();
    fs::write(mount_dir.join(".current.json.tmp"), b"{").unwrap();
    let mut g = f.clone();
    g.lineage.algorithm.version = "0.2.0".into();
    write(&dir, &g).unwrap();
    assert!(!left.exists());
    assert!(!mount_dir.join(".current.json.tmp").exists());
    assert_eq!(names(&mount_dir), ["current.json", "versions"]);
}

#[test]
fn a_fiche_a_reader_would_refuse_is_not_written() {
    let dir = temp_dir("refused");
    let mut f = fiche();
    f.terms.retain(|t| t.id != "axis1.ratio");
    match write(&dir, &f) {
        Err(WriteError::Refused(r)) => assert_eq!(r.rule, Some(Rule::NoAbsentTerm)),
        other => panic!("{other:?}"),
    }
    assert!(names(&dir).is_empty());
}

/// Writes `bytes` as the version the pointer designates, named by `name` (its sum, if `None`).
fn plant(dir: &Path, bytes: &[u8], name: Option<&str>) {
    let mount_dir = dir.join("eq6-validation");
    fs::create_dir_all(mount_dir.join("versions")).unwrap();
    let sum = name.map_or_else(|| Sha256::of(bytes).to_string(), str::to_owned);
    fs::write(
        mount_dir.join("versions").join(format!("{sum}.json")),
        bytes,
    )
    .unwrap();
    fs::write(
        mount_dir.join("current.json"),
        format!("{{\"format\":\"cyclops-fiche-current\",\"format_version\":\"1.0\",\"sha256\":\"{sum}\"}}"),
    )
    .unwrap();
}

fn reason(dir: &Path) -> Reason {
    let r = read_current(dir, &mount()).unwrap_err();
    assert!(r.to_string().starts_with(r.reason.as_str()), "{r}");
    r.reason
}

#[test]
fn a_reader_says_why_it_has_no_fiche() {
    // Absent: no directory, or no pointer.
    let dir = temp_dir("absent");
    assert_eq!(reason(&dir), Reason::Absent);
    fs::create_dir_all(dir.join("eq6-validation").join("versions")).unwrap();
    assert_eq!(reason(&dir), Reason::Absent);

    let good = encode(&fiche()).unwrap();

    // Corrupt: a byte changed, its sum no longer its name.
    let dir = temp_dir("altered");
    let mut altered = good.clone();
    let i = altered.iter().position(|b| *b == b'7').unwrap();
    altered[i] = b'8';
    plant(&dir, &altered, Some(Sha256::of(&good).as_str()));
    assert_eq!(reason(&dir), Reason::Corrupt);

    // Corrupt: the right sum of bytes that are not JSON.
    let dir = temp_dir("unreadable");
    plant(&dir, &good[..good.len() / 2], None);
    assert_eq!(reason(&dir), Reason::Corrupt);

    // Corrupt: the version the pointer designates is not there; the pointer unreadable.
    let dir = temp_dir("missing");
    plant(&dir, &good, None);
    fs::remove_file(
        dir.join("eq6-validation")
            .join("versions")
            .join(format!("{}.json", Sha256::of(&good))),
    )
    .unwrap();
    assert_eq!(reason(&dir), Reason::Corrupt);
    let r = read_current(&dir, &mount()).unwrap_err();
    assert!(r.detail.contains("is not there"), "{r}");
    // A version that is not a file cannot be read.
    let dir = temp_dir("version-dir");
    plant(&dir, &good, None);
    let version = dir
        .join("eq6-validation")
        .join("versions")
        .join(format!("{}.json", Sha256::of(&good)));
    fs::remove_file(&version).unwrap();
    fs::create_dir(&version).unwrap();
    let r = read_current(&dir, &mount()).unwrap_err();
    assert_eq!(r.reason, Reason::Corrupt);
    assert!(r.detail.contains("cannot be read"), "{r}");
    // A pointer that is not a file cannot be read: corrupt, not absent.
    let dir = temp_dir("pointer-dir");
    fs::create_dir_all(dir.join("eq6-validation").join("current.json")).unwrap();
    assert_eq!(reason(&dir), Reason::Corrupt);
    let dir = temp_dir("pointer");
    plant(&dir, &good, None);
    fs::write(
        dir.join("eq6-validation").join("current.json"),
        b"{\"format\":",
    )
    .unwrap();
    assert_eq!(reason(&dir), Reason::Corrupt);

    // Incompatible: a version of another major, rightly named; a pointer of another major.
    let dir = temp_dir("major");
    let text = String::from_utf8(good.clone())
        .unwrap()
        .replacen("\"1.0\"", "\"2.0\"", 1);
    plant(&dir, text.as_bytes(), None);
    assert_eq!(reason(&dir), Reason::Incompatible);
    let dir = temp_dir("pointer-major");
    plant(&dir, &good, None);
    fs::write(
        dir.join("eq6-validation").join("current.json"),
        format!(
            "{{\"format\":\"cyclops-fiche-current\",\"format_version\":\"2.0\",\"sha256\":\"{}\"}}",
            Sha256::of(&good)
        ),
    )
    .unwrap();
    assert_eq!(reason(&dir), Reason::Incompatible);

    // Invalid: rightly named, a rule broken; a pointer whose sum is not one.
    let dir = temp_dir("invalid");
    let text = String::from_utf8(good.clone()).unwrap().replacen(
        "\"state\":\"not_measured\",\"needs\"",
        "\"state\":\"not_measured\",\"value\":{},\"needs\"",
        1,
    );
    assert_ne!(text.as_bytes(), good);
    plant(&dir, text.as_bytes(), None);
    let r = read_current(&dir, &mount()).unwrap_err();
    assert_eq!(r.reason, Reason::Invalid);
    let dir = temp_dir("pointer-sum");
    plant(&dir, &good, Some("XYZ"));
    assert_eq!(reason(&dir), Reason::Invalid);

    // Invalid: a version of another mount under this one's directory.
    let dir = temp_dir("other-mount");
    let mut other = fiche();
    other.mount.id = MountId::new("eq6-other").unwrap();
    plant(&dir, &encode(&other).unwrap(), None);
    assert_eq!(reason(&dir), Reason::Invalid);

    // And the good one reads.
    let dir = temp_dir("good");
    plant(&dir, &good, None);
    assert_eq!(read_current(&dir, &mount()).unwrap().1.fiche, fiche());
}

#[test]
fn a_mount_id_is_a_name_not_a_path() {
    for bad in ["", "../etc", "EQ6", "eq6/validation", &"a".repeat(65)] {
        assert!(MountId::new(bad).is_none(), "{bad:?}");
    }
    assert!(MountId::new(&"a".repeat(64)).is_some());
    assert!(Sha256::parse(&"A".repeat(64)).is_none());
    assert!(Sha256::parse(&"a".repeat(63)).is_none());
    assert_eq!(
        Sha256::of(b"abc").as_str(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn a_pointer_of_a_later_minor_is_read_its_unknown_fields_ignored() {
    let good = encode(&fiche()).unwrap();
    let sum = Sha256::of(&good);
    for (version, read) in [("1.3", true), ("1.0", false)] {
        let dir = temp_dir(&format!("pointer-minor-{version}"));
        plant(&dir, &good, None);
        fs::write(
            dir.join("eq6-validation").join("current.json"),
            format!(
                "{{\"format\":\"cyclops-fiche-current\",\"format_version\":\"{version}\",\"sha256\":\"{sum}\",\"written_by\":\"c\"}}"
            ),
        )
        .unwrap();
        match read_current(&dir, &mount()) {
            Ok((s, _)) => assert!(read && s == sum, "{version}"),
            Err(r) => assert!(!read && r.reason == Reason::Invalid, "{version}: {r}"),
        }
    }
}

#[test]
fn a_write_error_says_its_step() {
    let e = WriteError::Io {
        step: Step::SyncVersions,
        error: std::io::Error::other("sync refused"),
    };
    assert_eq!(e.to_string(), "at step SyncVersions: sync refused");
    let mut f = fiche();
    f.terms.clear();
    let e = write(&temp_dir("refused-display"), &f).unwrap_err();
    assert!(
        e.to_string()
            .starts_with("the fiche is refused: fiche_invalid"),
        "{e}"
    );
}
