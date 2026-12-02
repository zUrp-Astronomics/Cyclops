//! The store of a mount's versions (§ 11): `<dir>/<mount.id>/versions/<sha256>.json` and the
//! pointer `<dir>/<mount.id>/current.json`, written by the only writer in five steps, read by any
//! reader with its reason when it cannot.
//!
//! The steps go through [`Fs`], whose operations are the durable ones of a POSIX file system; the
//! disk is [`Disk`], and the tests play a power cut at every operation on a model of what a cut
//! keeps.

use crate::decode::{self, Cx, Obj};
use crate::json::{self, Json};
use crate::model::{Fiche, MountId, Sha256};
use crate::{MAJOR, POINTER_FORMAT, Reading, Reason, Refusal, Rule};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// The operations of the store on a file system.
pub(crate) trait Fs {
    fn exists(&mut self, path: &Path) -> io::Result<bool>;
    /// The bytes of a file; `NotFound` if it is not there.
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    /// The names in a directory.
    fn list(&mut self, dir: &Path) -> io::Result<Vec<String>>;
    fn create_dir(&mut self, path: &Path) -> io::Result<()>;
    fn remove(&mut self, path: &Path) -> io::Result<()>;
    /// Creates or truncates `path`, writes `bytes`, and syncs the file.
    fn write_synced(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()>;
    /// Syncs a directory: the names in it become durable.
    fn sync_dir(&mut self, dir: &Path) -> io::Result<()>;
}

/// The disk.
pub(crate) struct Disk;

impl Fs for Disk {
    fn exists(&mut self, path: &Path) -> io::Result<bool> {
        path.try_exists()
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn list(&mut self, dir: &Path) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        Ok(names)
    }

    fn create_dir(&mut self, path: &Path) -> io::Result<()> {
        std::fs::create_dir(path)
    }

    fn remove(&mut self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn write_synced(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let mut file = std::fs::File::create(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn sync_dir(&mut self, dir: &Path) -> io::Result<()> {
        std::fs::File::open(dir)?.sync_all()
    }
}

/// The step of § 11 an error stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Making the directories, removing what an interrupted write left (`.tmp`).
    Prepare,
    /// 2: whether the version exists.
    Exists,
    /// 3: the version's temporary file, synced, renamed.
    Version,
    /// 4: the sync of `versions/`; its failure stops the write.
    SyncVersions,
    /// 5: the pointer.
    Pointer,
}

/// Why a write did not complete.
#[derive(Debug)]
pub enum WriteError {
    /// Step 1: the fiche is one a reader would refuse; nothing was written.
    Refused(Refusal),
    /// A file system operation failed at `step`; the pointer still designates the version it did.
    Io { step: Step, error: io::Error },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::Refused(r) => write!(f, "the fiche is refused: {r}"),
            WriteError::Io { step, error } => write!(f, "at step {step:?}: {error}"),
        }
    }
}

impl std::error::Error for WriteError {}

/// What a write did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The version's name.
    pub sha256: Sha256,
    /// A new version file: `false` if the same bytes were there already (§ 10.3: a pass that
    /// produces nothing new creates nothing).
    pub created: bool,
    /// The pointer was written: `false` if it designated this version already.
    pub pointed: bool,
}

/// Writes `fiche` as a version of its mount under `dir`, and points the mount's current version
/// to it (§ 11, steps 1 to 5). A temporary file an interrupted write left is removed first.
pub fn write(dir: &Path, fiche: &Fiche) -> Result<Written, WriteError> {
    write_with(&mut Disk, dir, fiche)
}

/// Reads the current version of `mount` under `dir`: the pointer, the version it designates, its
/// sum against its name, its format (§ 10.4), its rules (§ 2). Its sum is returned with it.
pub fn read_current(dir: &Path, mount: &MountId) -> Result<(Sha256, Reading), Refusal> {
    read_with(&mut Disk, dir, mount)
}

const VERSIONS: &str = "versions";
const POINTER: &str = "current.json";
const POINTER_TMP: &str = ".current.json.tmp";

fn io_at(step: Step) -> impl Fn(io::Error) -> WriteError {
    move |error| WriteError::Io { step, error }
}

/// Makes `path` and its missing parents, each made durable in its parent.
fn make_dirs(fs: &mut dyn Fs, path: &Path) -> io::Result<()> {
    if fs.exists(path)? {
        return Ok(());
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        make_dirs(fs, parent)?;
        fs.create_dir(path)?;
        fs.sync_dir(parent)
    } else {
        fs.create_dir(path)
    }
}

/// A temporary file of the store: `.<64 hex>.json.tmp` in `versions/`.
fn is_version_tmp(name: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|n| n.strip_suffix(".json.tmp"))
        .is_some_and(|sum| Sha256::parse(sum).is_some())
}

pub(crate) fn write_with(
    fs: &mut dyn Fs,
    dir: &Path,
    fiche: &Fiche,
) -> Result<Written, WriteError> {
    // 1. The bytes, read back and checked against the rules.
    let bytes = crate::encode(fiche).map_err(WriteError::Refused)?;
    let mount_dir = dir.join(fiche.mount.id.as_str());
    let versions = mount_dir.join(VERSIONS);

    let prepare = io_at(Step::Prepare);
    make_dirs(fs, &versions).map_err(&prepare)?;
    for name in fs.list(&versions).map_err(&prepare)? {
        if is_version_tmp(&name) {
            fs.remove(&versions.join(name)).map_err(&prepare)?;
        }
    }
    let pointer_tmp = mount_dir.join(POINTER_TMP);
    if fs.exists(&pointer_tmp).map_err(&prepare)? {
        fs.remove(&pointer_tmp).map_err(&prepare)?;
    }

    // 2. Its sum; the same version already there: nothing new.
    let sha256 = Sha256::of(&bytes);
    let path = versions.join(format!("{sha256}.json"));
    let created = !fs.exists(&path).map_err(io_at(Step::Exists))?;
    if created {
        // 3. A temporary file, synced, renamed.
        let tmp = versions.join(format!(".{sha256}.json.tmp"));
        let step = io_at(Step::Version);
        fs.write_synced(&tmp, &bytes).map_err(&step)?;
        fs.rename(&tmp, &path).map_err(&step)?;
        // 4. The name made durable before anything designates it; its failure stops the write.
        fs.sync_dir(&versions).map_err(io_at(Step::SyncVersions))?;
    }

    // 5. The pointer, the same way, unless it designates this version already.
    let pointer_path = mount_dir.join(POINTER);
    let pointer = pointer_bytes(&sha256);
    let step = io_at(Step::Pointer);
    let pointed = match fs.read(&pointer_path) {
        Ok(current) if current == pointer => false,
        Ok(_) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(e) => return Err(step(e)),
    };
    if pointed {
        fs.write_synced(&pointer_tmp, &pointer).map_err(&step)?;
        fs.rename(&pointer_tmp, &pointer_path).map_err(&step)?;
        fs.sync_dir(&mount_dir).map_err(&step)?;
    }
    Ok(Written {
        sha256,
        created,
        pointed,
    })
}

/// The pointer's bytes, in the canonical form.
fn pointer_bytes(sha256: &Sha256) -> Vec<u8> {
    let doc = Json::Object(vec![
        ("format".into(), Json::String(POINTER_FORMAT.into())),
        (
            "format_version".into(),
            Json::String(crate::FORMAT_VERSION.into()),
        ),
        ("sha256".into(), Json::String(sha256.as_str().into())),
    ]);
    let mut out = String::new();
    json::write(&doc, &mut out);
    out.into_bytes()
}

fn corrupt(at: &str, detail: impl Into<String>) -> Refusal {
    Refusal::new(Reason::Corrupt, at, detail)
}

/// The sum a pointer designates, under the same conduct as a version (§ 10.4).
fn read_pointer(bytes: &[u8]) -> Result<Sha256, Refusal> {
    let doc = json::parse(bytes).map_err(|e| {
        corrupt(
            POINTER,
            format!("the pointer does not read: {} at byte {}", e.what, e.offset),
        )
    })?;
    let minor = decode::format_of(&doc, POINTER_FORMAT, "format_version").map_err(|mut r| {
        r.at = POINTER.into();
        r
    })?;
    decode::scan(&doc, POINTER)?;
    let cx = Cx {
        lenient: minor > crate::MINOR,
    };
    let mut o = Obj::new(&doc, POINTER, &cx, "§ 11")?;
    o.req("format")?;
    o.req("format_version")?;
    let (s, s_at) = o.req("sha256")?;
    let sha = match s {
        Json::String(text) => Sha256::parse(text),
        _ => None,
    }
    .ok_or_else(|| {
        Refusal::invalid(
            Rule::Form("§ 11"),
            &s_at,
            "64 lowercase hexadecimal digits expected",
        )
    })?;
    o.finish()?;
    debug_assert_eq!(MAJOR, 1);
    Ok(sha)
}

pub(crate) fn read_with(
    fs: &mut dyn Fs,
    dir: &Path,
    mount: &MountId,
) -> Result<(Sha256, Reading), Refusal> {
    let mount_dir = dir.join(mount.as_str());
    let pointer = match fs.read(&mount_dir.join(POINTER)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(Refusal::new(
                Reason::Absent,
                POINTER,
                format!("no pointer: no fiche for the mount {}", mount.as_str()),
            ));
        }
        Err(e) => return Err(corrupt(POINTER, format!("the pointer cannot be read: {e}"))),
    };
    let sha256 = read_pointer(&pointer)?;
    let name = format!("{VERSIONS}/{sha256}.json");
    let path: PathBuf = mount_dir.join(VERSIONS).join(format!("{sha256}.json"));
    let bytes = match fs.read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(corrupt(
                &name,
                "the version the pointer designates is not there",
            ));
        }
        Err(e) => return Err(corrupt(&name, format!("the version cannot be read: {e}"))),
    };
    let sum = Sha256::of(&bytes);
    if sum != sha256 {
        return Err(corrupt(
            &name,
            format!("its bytes' sum is {sum}, not its name"),
        ));
    }
    let reading = crate::decode(&bytes)?;
    if reading.fiche.mount.id != *mount {
        return Err(Refusal::invalid(
            Rule::Form("§ 11"),
            "mount.id",
            format!(
                "the version of {:?} is under the directory of {:?}",
                reading.fiche.mount.id.as_str(),
                mount.as_str()
            ),
        ));
    }
    Ok((sha256, reading))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A file system that keeps, for each directory and each file, what is durable apart from
    /// what is not yet; and that a power cut stops after a given number of operations, in the
    /// middle of a write if need be.
    #[derive(Clone, Debug)]
    struct Model {
        nodes: Vec<Node>,
        /// The operations left before the cut; `None`: no cut.
        budget: Option<usize>,
        /// Of a write the cut stops, the bytes that reach the file.
        partial: usize,
        cut: bool,
        /// A directory whose sync fails.
        failing_sync: Option<PathBuf>,
    }

    #[derive(Clone, Debug)]
    enum Node {
        Dir {
            names: BTreeMap<String, usize>,
            durable: BTreeMap<String, usize>,
        },
        File {
            data: Vec<u8>,
            durable: Vec<u8>,
        },
    }

    impl Model {
        fn new() -> Self {
            Model {
                nodes: vec![Node::Dir {
                    names: BTreeMap::new(),
                    durable: BTreeMap::new(),
                }],
                budget: None,
                partial: 0,
                cut: false,
                failing_sync: None,
            }
        }

        fn names(&mut self, i: usize) -> &mut BTreeMap<String, usize> {
            match &mut self.nodes[i] {
                Node::Dir { names, .. } => names,
                Node::File { .. } => panic!("not a directory"),
            }
        }

        fn lookup(&self, path: &Path) -> Option<usize> {
            let mut i = 0;
            for c in path.components().skip(1) {
                let name = c.as_os_str().to_str()?;
                match &self.nodes[i] {
                    Node::Dir { names, .. } => i = *names.get(name)?,
                    Node::File { .. } => return None,
                }
            }
            Some(i)
        }

        fn parent_and_name(&self, path: &Path) -> io::Result<(usize, String)> {
            let parent = self
                .lookup(path.parent().ok_or_else(not_found)?)
                .ok_or_else(not_found)?;
            Ok((
                parent,
                path.file_name().unwrap().to_str().unwrap().to_owned(),
            ))
        }

        /// One operation that changes the state: the cut may fall before it.
        fn step(&mut self) -> io::Result<()> {
            if self.cut {
                return Err(io::Error::other("power cut"));
            }
            match &mut self.budget {
                Some(0) => {
                    self.cut = true;
                    Err(io::Error::other("power cut"))
                }
                Some(n) => {
                    *n -= 1;
                    Ok(())
                }
                None => Ok(()),
            }
        }

        /// The state after a cut: each directory keeps its durable names or, if `keep` says so,
        /// those it had; each file its durable bytes or the ones it had. Every combination is a
        /// state a disk may show.
        fn after_cut(&self, keep: &[bool]) -> Model {
            let mut m = self.clone();
            for (i, node) in m.nodes.iter_mut().enumerate() {
                let kept = keep.get(i).copied().unwrap_or(false);
                match node {
                    Node::Dir { names, durable } => {
                        if !kept {
                            *names = durable.clone();
                        }
                        *durable = names.clone();
                    }
                    Node::File { data, durable } => {
                        if !kept {
                            *data = durable.clone();
                        }
                        *durable = data.clone();
                    }
                }
            }
            m.budget = None;
            m.cut = false;
            m
        }

        /// The nodes whose state a cut may change.
        fn pending(&self) -> Vec<usize> {
            (0..self.nodes.len())
                .filter(|i| match &self.nodes[*i] {
                    Node::Dir { names, durable } => names != durable,
                    Node::File { data, durable } => data != durable,
                })
                .collect()
        }

        fn files_named(&self, suffix: &str) -> usize {
            let mut count = 0;
            let mut stack = vec![0];
            while let Some(i) = stack.pop() {
                if let Node::Dir { names, .. } = &self.nodes[i] {
                    for (name, child) in names {
                        if name.ends_with(suffix) {
                            count += 1;
                        }
                        stack.push(*child);
                    }
                }
            }
            count
        }
    }

    fn not_found() -> io::Error {
        io::Error::from(io::ErrorKind::NotFound)
    }

    impl Fs for Model {
        fn exists(&mut self, path: &Path) -> io::Result<bool> {
            if self.cut {
                return Err(io::Error::other("power cut"));
            }
            Ok(self.lookup(path).is_some())
        }

        fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
            if self.cut {
                return Err(io::Error::other("power cut"));
            }
            match self.lookup(path).map(|i| &self.nodes[i]) {
                Some(Node::File { data, .. }) => Ok(data.clone()),
                _ => Err(not_found()),
            }
        }

        fn list(&mut self, dir: &Path) -> io::Result<Vec<String>> {
            if self.cut {
                return Err(io::Error::other("power cut"));
            }
            let i = self.lookup(dir).ok_or_else(not_found)?;
            Ok(self.names(i).keys().cloned().collect())
        }

        fn create_dir(&mut self, path: &Path) -> io::Result<()> {
            self.step()?;
            let (parent, name) = self.parent_and_name(path)?;
            self.nodes.push(Node::Dir {
                names: BTreeMap::new(),
                durable: BTreeMap::new(),
            });
            let i = self.nodes.len() - 1;
            self.names(parent).insert(name, i);
            Ok(())
        }

        fn remove(&mut self, path: &Path) -> io::Result<()> {
            self.step()?;
            let (parent, name) = self.parent_and_name(path)?;
            self.names(parent).remove(&name).ok_or_else(not_found)?;
            Ok(())
        }

        fn write_synced(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
            // Three operations: create (or truncate), write, sync.
            self.step()?;
            let (parent, name) = self.parent_and_name(path)?;
            let i = match self.names(parent).get(&name) {
                Some(i) => *i,
                None => {
                    self.nodes.push(Node::File {
                        data: Vec::new(),
                        durable: Vec::new(),
                    });
                    let i = self.nodes.len() - 1;
                    self.names(parent).insert(name, i);
                    i
                }
            };
            if let Node::File { data, .. } = &mut self.nodes[i] {
                data.clear();
            }
            if let Err(e) = self.step() {
                let partial = self.partial.min(bytes.len());
                if let Node::File { data, .. } = &mut self.nodes[i] {
                    data.extend_from_slice(&bytes[..partial]);
                }
                return Err(e);
            }
            if let Node::File { data, .. } = &mut self.nodes[i] {
                data.extend_from_slice(bytes);
            }
            self.step()?;
            if let Node::File { data, durable } = &mut self.nodes[i] {
                *durable = data.clone();
            }
            Ok(())
        }

        fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
            self.step()?;
            let (fp, fname) = self.parent_and_name(from)?;
            let (tp, tname) = self.parent_and_name(to)?;
            let i = self.names(fp).remove(&fname).ok_or_else(not_found)?;
            self.names(tp).insert(tname, i);
            Ok(())
        }

        fn sync_dir(&mut self, dir: &Path) -> io::Result<()> {
            self.step()?;
            if self.failing_sync.as_deref() == Some(dir) {
                return Err(io::Error::other("sync refused"));
            }
            let i = self.lookup(dir).ok_or_else(not_found)?;
            if let Node::Dir { names, durable } = &mut self.nodes[i] {
                *durable = names.clone();
            }
            Ok(())
        }
    }

    fn example() -> Fiche {
        crate::decode(crate::contract_example().as_bytes())
            .unwrap()
            .fiche
    }

    /// Another version of the same mount: the same fiche, another algorithm.
    fn other(f: &Fiche) -> Fiche {
        let mut g = f.clone();
        g.lineage.algorithm.version = "0.2.0".into();
        g
    }

    fn mount() -> MountId {
        MountId::new("eq6-validation").unwrap()
    }

    const DIR: &str = "/var/lib/cyclops/fiche";

    /// What a reader finds: `None` without a fiche (absent), else the sum it reads; any other
    /// refusal is a store left broken.
    fn current(m: &mut Model) -> Option<Sha256> {
        match read_with(m, Path::new(DIR), &mount()) {
            Ok((sha, _)) => Some(sha),
            Err(r) if r.reason == Reason::Absent => None,
            Err(r) => panic!("a cut left the store broken: {r}"),
        }
    }

    /// The number of operations a write makes on `m` without a cut.
    fn operations(m: &Model, f: &Fiche) -> usize {
        let mut count = 0;
        loop {
            let mut probe = m.clone();
            probe.budget = Some(count);
            match write_with(&mut probe, Path::new(DIR), f) {
                Ok(_) => return count,
                Err(_) => count += 1,
            }
        }
    }

    /// Cuts a write of `f` on `start` at every operation — every step of 1 to 5, a write in its
    /// first byte, its middle and its last — and every state a disk may show after it: the
    /// pointer designates the old version or the new one, never a partial file; the next write
    /// removes what the cut left and completes.
    fn cut_everywhere(start: &Model, f: &Fiche) {
        let new = Sha256::of(&crate::encode(f).unwrap());
        let mut before = start.clone();
        let old = current(&mut before);
        let total = operations(start, f);
        assert!(total >= 8, "{total} operations");
        let mut states = 0;
        for budget in 0..=total {
            for partial in [0, 1, 4096, usize::MAX] {
                let mut m = start.clone();
                m.budget = Some(budget);
                m.partial = partial;
                let result = write_with(&mut m, Path::new(DIR), f);
                assert_eq!(result.is_ok(), budget == total, "budget {budget}");
                let pending = m.pending();
                assert!(pending.len() <= 12, "{} nodes pending", pending.len());
                for mask in 0..(1u32 << pending.len()) {
                    let mut keep = vec![false; m.nodes.len()];
                    for (bit, node) in pending.iter().enumerate() {
                        keep[*node] = mask & (1 << bit) != 0;
                    }
                    let mut after = m.after_cut(&keep);
                    let found = current(&mut after);
                    if result.is_ok() {
                        assert_eq!(found, Some(new.clone()), "a completed write is durable");
                    } else {
                        assert!(
                            found == old || found == Some(new.clone()),
                            "budget {budget}: the pointer designates {found:?}"
                        );
                    }
                    // The next pass.
                    let written = write_with(&mut after, Path::new(DIR), f).unwrap();
                    assert_eq!(written.sha256, new);
                    assert_eq!(current(&mut after), Some(new.clone()));
                    assert_eq!(after.files_named(".tmp"), 0, "a .tmp left");
                    states += 1;
                }
            }
        }
        assert!(states > total * 4);
    }

    #[test]
    fn a_power_cut_never_leaves_a_half_written_version() {
        let f = example();
        // The first version of the mount: before it, no fiche.
        cut_everywhere(&Model::new(), &f);
        // A second version over a first.
        let mut m = Model::new();
        write_with(&mut m, Path::new(DIR), &f).unwrap();
        let settled = m.after_cut(&[]);
        cut_everywhere(&settled, &other(&f));
    }

    #[test]
    fn a_failed_sync_of_versions_stops_the_write_before_the_pointer() {
        let f = example();
        let mut m = Model::new();
        let first = write_with(&mut m, Path::new(DIR), &f).unwrap();
        m.failing_sync = Some(Path::new(DIR).join("eq6-validation").join(VERSIONS));
        match write_with(&mut m, Path::new(DIR), &other(&f)) {
            Err(WriteError::Io {
                step: Step::SyncVersions,
                ..
            }) => {}
            other => panic!("{other:?}"),
        }
        assert_eq!(current(&mut m), Some(first.sha256));
    }

    #[test]
    fn the_writer_makes_its_directories_durable() {
        let f = example();
        let mut m = Model::new();
        write_with(&mut m, Path::new(DIR), &f).unwrap();
        // Nothing kept but what was synced.
        let mut after = m.after_cut(&[]);
        assert!(current(&mut after).is_some());
    }

    #[test]
    fn only_the_stores_temporary_files_are_removed() {
        assert!(is_version_tmp(&format!(".{}.json.tmp", "a".repeat(64))));
        assert!(!is_version_tmp(&format!("{}.json.tmp", "a".repeat(64))));
        assert!(!is_version_tmp(&format!(".{}.json", "a".repeat(64))));
        assert!(!is_version_tmp(".notes.json.tmp"));
    }
}
