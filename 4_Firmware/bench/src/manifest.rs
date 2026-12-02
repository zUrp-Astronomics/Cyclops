// SOURCE: cyclops — 4_Firmware/bench/src/manifest.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! The two manifests the image build writes, one `key=value` line per entry (`#` starts a
//! comment):
//!
//! - `variants.txt`, the compilation variants of cyclops-solve
//!   (`image/br2-external/package/cyclops-bench/build-variants.sh`), one line per variant:
//!   `variant=R target=… linkage=dynamic libc=glibc linker=… cargo_env="…" rustflags="…"
//!   binary=R/cyclops-solve size=… sha256=… checked="…" about="…"`;
//! - `frames.txt`, the frames measured (`ci/build-image.sh`), one line per frame:
//!   `image=imx296-orion sensor=imx296 size=1456x1088 format=R10_CSI2P
//!   frame=frames/imx296-orion.cyraw db=db/imx296-16mm.t3db fov_deg=17.84 ra_deg=83.8
//!   dec_deg=-1.2 roll_deg=0`.
//!
//! Paths in a manifest are relative to the manifest's own directory, so that the build checks a
//! variant on the same files, at another place, as the card measures it.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::kv::Fields;

/// A compilation variant of cyclops-solve.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// Its short name (`R`, `A`, …), which the results use.
    pub name: String,
    /// The Rust target triple.
    pub target: String,
    /// `dynamic` or `static`.
    pub linkage: String,
    /// The C library it is linked against (`glibc`, `musl`).
    pub libc: String,
    /// What links it.
    pub linker: String,
    /// The cargo environment that differs from the reference (`CARGO_PROFILE_RELEASE_LTO=fat …`).
    pub cargo_env: String,
    /// `RUSTFLAGS`.
    pub rustflags: String,
    /// The binary.
    pub binary: PathBuf,
    /// Its size in bytes and SHA-256, as built.
    pub size: u64,
    pub sha256: String,
    /// How the build checked it (`qemu-aarch64 -cpu cortex-a53`, …).
    pub checked: String,
    /// What it is, in a few words.
    pub about: String,
}

/// A frame measured, and where it was rendered.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Its short name (`imx296-orion`, …).
    pub name: String,
    pub sensor: String,
    /// `WIDTHxHEIGHT` of the frame.
    pub size: String,
    pub format: String,
    pub frame: PathBuf,
    pub database: PathBuf,
    pub fov_deg: f64,
    pub expected: Pointing,
}

/// A pointing, in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointing {
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub roll_deg: f64,
}

impl fmt::Display for Pointing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ra {} dec {} roll {}",
            self.ra_deg, self.dec_deg, self.roll_deg
        )
    }
}

/// A line of a manifest that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError {
    pub file: PathBuf,
    pub line: usize,
    pub what: String,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file.display(), self.line, self.what)
    }
}

impl std::error::Error for ManifestError {}

fn entries(file: &Path) -> Result<Vec<(usize, Fields)>, ManifestError> {
    let text = std::fs::read_to_string(file).map_err(|error| ManifestError {
        file: file.to_owned(),
        line: 0,
        what: error.to_string(),
    })?;
    Ok(text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .map(|(at, line)| (at + 1, Fields::parse(line)))
        .collect())
}

struct Reader<'a> {
    file: &'a Path,
    line: usize,
    fields: &'a Fields,
}

impl Reader<'_> {
    fn error(&self, what: String) -> ManifestError {
        ManifestError {
            file: self.file.to_owned(),
            line: self.line,
            what,
        }
    }

    fn text(&self, key: &str) -> Result<String, ManifestError> {
        self.fields
            .get(key)
            .map(str::to_owned)
            .ok_or_else(|| self.error(format!("no `{key}`")))
    }

    fn word(&self, key: &str) -> Result<String, ManifestError> {
        let value = self.text(key)?;
        if value.is_empty() {
            return Err(self.error(format!("`{key}` is empty")));
        }
        Ok(value)
    }

    fn number(&self, key: &str) -> Result<f64, ManifestError> {
        self.fields
            .number(key)
            .filter(|value| value.is_finite())
            .ok_or_else(|| self.error(format!("`{key}` is not a number")))
    }

    fn path(&self, key: &str) -> Result<PathBuf, ManifestError> {
        let dir = self.file.parent().unwrap_or(Path::new("."));
        Ok(dir.join(self.word(key)?))
    }
}

/// Reads `variants.txt`. Names are unique, and there is at least one variant.
pub fn read_variants(file: &Path) -> Result<Vec<Variant>, ManifestError> {
    let mut variants: Vec<Variant> = Vec::new();
    for (line, fields) in entries(file)? {
        let r = Reader {
            file,
            line,
            fields: &fields,
        };
        let variant = Variant {
            name: r.word("variant")?,
            target: r.word("target")?,
            linkage: r.word("linkage")?,
            libc: r.word("libc")?,
            linker: r.word("linker")?,
            cargo_env: r.text("cargo_env")?,
            rustflags: r.text("rustflags")?,
            binary: r.path("binary")?,
            size: r
                .word("size")?
                .parse()
                .map_err(|_| r.error("`size` is not a byte count".into()))?,
            sha256: r.word("sha256")?,
            checked: r.text("checked")?,
            about: r.text("about")?,
        };
        if variants.iter().any(|known| known.name == variant.name) {
            return Err(r.error(format!("variant {} is listed twice", variant.name)));
        }
        variants.push(variant);
    }
    if variants.is_empty() {
        return Err(ManifestError {
            file: file.to_owned(),
            line: 0,
            what: "no variant".into(),
        });
    }
    Ok(variants)
}

/// Reads `frames.txt`. Names are unique, and there is at least one frame.
pub fn read_frames(file: &Path) -> Result<Vec<Frame>, ManifestError> {
    let mut frames: Vec<Frame> = Vec::new();
    for (line, fields) in entries(file)? {
        let r = Reader {
            file,
            line,
            fields: &fields,
        };
        let frame = Frame {
            name: r.word("image")?,
            sensor: r.word("sensor")?,
            size: r.word("size")?,
            format: r.word("format")?,
            frame: r.path("frame")?,
            database: r.path("db")?,
            fov_deg: r.number("fov_deg")?,
            expected: Pointing {
                ra_deg: r.number("ra_deg")?,
                dec_deg: r.number("dec_deg")?,
                roll_deg: r.number("roll_deg")?,
            },
        };
        if frames.iter().any(|known| known.name == frame.name) {
            return Err(r.error(format!("frame {} is listed twice", frame.name)));
        }
        frames.push(frame);
    }
    if frames.is_empty() {
        return Err(ManifestError {
            file: file.to_owned(),
            line: 0,
            what: "no frame".into(),
        });
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cyclops-bench-manifest-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const VARIANT: &str = "variant=R target=aarch64-unknown-linux-gnu linkage=dynamic libc=glibc linker=cc cargo_env=\"\" rustflags=\"-C target-cpu=cortex-a53\" binary=R/cyclops-solve size=123 sha256=ab checked=\"qemu-aarch64 -cpu cortex-a53\" about=\"the reference\"";

    #[test]
    fn variants_are_read_with_paths_relative_to_the_manifest() {
        let dir = temp_dir("variants");
        let file = write(&dir, "variants.txt", &format!("# a comment\n\n{VARIANT}\n"));
        let variants = read_variants(&file).unwrap();
        assert_eq!(variants.len(), 1);
        let v = &variants[0];
        assert_eq!(v.name, "R");
        assert_eq!(v.cargo_env, "");
        assert_eq!(v.rustflags, "-C target-cpu=cortex-a53");
        assert_eq!(v.binary, dir.join("R/cyclops-solve"));
        assert_eq!(v.size, 123);
        assert_eq!(v.checked, "qemu-aarch64 -cpu cortex-a53");
    }

    #[test]
    fn a_variant_twice_or_none_is_refused() {
        let dir = temp_dir("twice");
        let twice = write(&dir, "twice.txt", &format!("{VARIANT}\n{VARIANT}\n"));
        assert!(read_variants(&twice).unwrap_err().what.contains("twice"));
        let none = write(&dir, "none.txt", "# nothing\n");
        assert_eq!(read_variants(&none).unwrap_err().what, "no variant");
        let missing = write(&dir, "missing.txt", "variant=R target=x\n");
        let error = read_variants(&missing).unwrap_err();
        assert_eq!(error.line, 1);
        assert!(error.what.contains("linkage"), "{error}");
    }

    #[test]
    fn frames_are_read() {
        let dir = temp_dir("frames");
        let file = write(
            &dir,
            "frames.txt",
            "image=imx296-orion sensor=imx296 size=1456x1088 format=R10_CSI2P frame=frames/a.cyraw db=db/x.t3db fov_deg=17.84 ra_deg=83.8 dec_deg=-1.2 roll_deg=0\n",
        );
        let frames = read_frames(&file).unwrap();
        assert_eq!(frames[0].name, "imx296-orion");
        assert_eq!(frames[0].frame, dir.join("frames/a.cyraw"));
        assert_eq!(frames[0].database, dir.join("db/x.t3db"));
        assert_eq!(frames[0].fov_deg, 17.84);
        assert_eq!(
            frames[0].expected,
            Pointing {
                ra_deg: 83.8,
                dec_deg: -1.2,
                roll_deg: 0.0
            }
        );
        let bad = write(
            &dir,
            "bad.txt",
            "image=a sensor=b size=c format=d frame=e db=f fov_deg=x ra_deg=1 dec_deg=1 roll_deg=1\n",
        );
        assert!(read_frames(&bad).unwrap_err().what.contains("fov_deg"));
    }
}
