// SOURCE: cyclops — 4_Firmware/stardb/src/catalog.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The star catalogue, pinned by fingerprint.
//!
//! Every database is generated from `gaia_merged.bin`, the one file of the PyPI package
//! `gaia-catalog` 0.1.2 (the only version published): Gaia DR3 down to magnitude about 10, with 70
//! Hipparcos 2 stars, the brightest of the sky, that Gaia does not measure. Its licences are in
//! `4_Firmware/stardb/DATA-LICENCES.md`.
//!
//! The file is pinned twice: by the fingerprint of the package archive it is taken from, and by
//! its own. The generator checks the second one and refuses any other file.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The PyPI package that ships the catalogue.
pub const PACKAGE: &str = "gaia-catalog";
/// Its version.
pub const PACKAGE_VERSION: &str = "0.1.2";
/// Where the package's source archive is downloaded from.
pub const SDIST_URL: &str = "https://files.pythonhosted.org/packages/3a/46/4484177cc9781eff8c719b629f7f839f774c10d6b79c2cfc4c6935792a8b/gaia_catalog-0.1.2.tar.gz";
/// SHA-256 of that archive, as PyPI publishes it.
pub const SDIST_SHA256: &str = "ef13382c378c3c239197aba3555f0b3fc164fdfae036f3448dd90ead54ac5673";
/// The catalogue's path inside the archive.
pub const SDIST_MEMBER: &str = "gaia_catalog-0.1.2/gaia_catalog/data/gaia_merged.bin";
/// The catalogue's file name.
pub const FILE_NAME: &str = "gaia_merged.bin";
/// Its size, in bytes: a 16-byte header and 482 176 stars of 36 bytes.
pub const FILE_BYTES: u64 = 17_358_352;
/// SHA-256 of the catalogue file itself.
pub const FILE_SHA256: &str = "95ba872e71d56cab92d706320d1e1533956fa108bc93f6b1383345ef0095faca";

/// SHA-256 of `bytes`, in lower-case hexadecimal, as `sha256sum` prints it.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Why a catalogue file is refused.
#[derive(Debug)]
pub enum CatalogError {
    Read { path: PathBuf, error: io::Error },
    Size { path: PathBuf, found: u64 },
    Fingerprint { path: PathBuf, found: String },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Read { path, error } => {
                write!(f, "cannot read the catalogue {}: {error}", path.display())
            }
            CatalogError::Size { path, found } => write!(
                f,
                "{} is {found} bytes, not the {FILE_BYTES} bytes of {FILE_NAME} from {PACKAGE} {PACKAGE_VERSION}",
                path.display()
            ),
            CatalogError::Fingerprint { path, found } => write!(
                f,
                "{} has SHA-256 {found}, not {FILE_SHA256}, the pinned {FILE_NAME} from {PACKAGE} {PACKAGE_VERSION}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

/// Checks that `path` is the pinned catalogue file: its size first, then its SHA-256.
pub fn check_file(path: &Path) -> Result<(), CatalogError> {
    let read_error = |error| CatalogError::Read {
        path: path.to_path_buf(),
        error,
    };
    let mut file = File::open(path).map_err(read_error)?;
    let size = file.metadata().map_err(read_error)?.len();
    if size != FILE_BYTES {
        return Err(CatalogError::Size {
            path: path.to_path_buf(),
            found: size,
        });
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer).map_err(read_error)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let found = hex(&hasher.finalize());
    if found != FILE_SHA256 {
        return Err(CatalogError::Fingerprint {
            path: path.to_path_buf(),
            found,
        });
    }
    Ok(())
}
