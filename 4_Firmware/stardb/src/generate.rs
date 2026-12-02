// SOURCE: cyclops — 4_Firmware/stardb/src/generate.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The generation of a database: the pinned catalogue, through tetra3's own generator.

use std::fmt;
use std::path::Path;

use crate::catalog::{self, CatalogError};
use crate::params::Params;
use crate::record::{Mismatch, Record};

/// A generated database: its bytes, as tetra3 serializes them, and its record.
#[derive(Debug, Clone)]
pub struct Generated {
    pub bytes: Vec<u8>,
    pub record: Record,
}

/// Why a generation failed.
#[derive(Debug)]
pub enum GenerateError {
    Params(String),
    Catalog(CatalogError),
    NonUtf8Path,
    Tetra3(String),
    /// The database does not match the record made from it: a bug, never an input error.
    SelfCheck(Mismatch),
}

impl fmt::Display for GenerateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GenerateError::Params(reason) => write!(f, "parameters refused: {reason}"),
            GenerateError::Catalog(error) => write!(f, "{error}"),
            GenerateError::NonUtf8Path => {
                write!(f, "the catalogue path is not UTF-8, which tetra3 needs")
            }
            GenerateError::Tetra3(error) => write!(f, "tetra3 generation failed: {error}"),
            GenerateError::SelfCheck(mismatch) => {
                write!(f, "the generated database fails its own record: {mismatch}")
            }
        }
    }
}

impl std::error::Error for GenerateError {}

impl From<CatalogError> for GenerateError {
    fn from(error: CatalogError) -> Self {
        GenerateError::Catalog(error)
    }
}

/// Generates the database of `params` from the catalogue file at `catalog_path`.
///
/// The parameters are checked first, then the catalogue: a file that is not the pinned
/// `gaia_merged.bin` is refused before anything is generated. tetra3 then reads the file by its
/// path, so the file is checked again once the generation is done: a file replaced in between is
/// refused too. The result is checked against its own record before it is returned.
pub fn generate(catalog_path: &Path, params: &Params) -> Result<Generated, GenerateError> {
    params.validate().map_err(GenerateError::Params)?;
    catalog::check_file(catalog_path)?;
    let path = catalog_path.to_str().ok_or(GenerateError::NonUtf8Path)?;
    let database = tetra3::SolverDatabase::generate_from_gaia(path, &params.config())
        .map_err(|error| GenerateError::Tetra3(error.to_string()))?;
    catalog::check_file(catalog_path)?;
    let bytes = database
        .to_bytes()
        .map_err(|error| GenerateError::Tetra3(error.to_string()))?;
    let record = Record::describe(params, &database, &bytes);
    record.check(&bytes).map_err(GenerateError::SelfCheck)?;
    Ok(Generated { bytes, record })
}
