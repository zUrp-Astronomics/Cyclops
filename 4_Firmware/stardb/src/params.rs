// SOURCE: cyclops — 4_Firmware/stardb/src/params.rs
// AUTHOR: engineer
// DATE: 2026-10-11
// STATUS: active

//! The parameters of a database generation.
//!
//! The field-of-view band is the one parameter always given. Every other one starts at tetra3's
//! own default (`GenerateDatabaseConfig::default()`), and the record of each database writes them
//! all, so that a change of default in another tetra3 version shows in the record.

use tetra3::GenerateDatabaseConfig;

/// Every parameter of `tetra3::GenerateDatabaseConfig`, with the field of view in a band.
#[derive(Debug, Clone, PartialEq)]
pub struct Params {
    /// Smallest horizontal field of view the database solves, in degrees.
    pub min_fov_deg: f32,
    /// Largest horizontal field of view the database solves, in degrees.
    pub max_fov_deg: f32,
    /// Faintest star kept; `None` lets tetra3 compute it from the star density the band needs.
    pub star_max_magnitude: Option<f32>,
    pub pattern_max_error: f32,
    pub lattice_field_oversampling: u32,
    pub patterns_per_lattice_field: u32,
    pub verification_stars_per_fov: u32,
    pub multiscale_step: f32,
    /// Year the proper motions are carried to; `None` keeps the catalogue's epoch.
    pub epoch_proper_motion_year: Option<f64>,
    pub catalog_nside: u32,
}

impl Params {
    /// The band `[min_fov_deg, max_fov_deg]`, every other parameter at tetra3's default.
    /// Not checked: see [`Params::validate`].
    pub fn for_band(min_fov_deg: f32, max_fov_deg: f32) -> Params {
        let defaults = GenerateDatabaseConfig::default();
        Params {
            min_fov_deg,
            max_fov_deg,
            star_max_magnitude: defaults.star_max_magnitude,
            pattern_max_error: defaults.pattern_max_error,
            lattice_field_oversampling: defaults.lattice_field_oversampling,
            patterns_per_lattice_field: defaults.patterns_per_lattice_field,
            verification_stars_per_fov: defaults.verification_stars_per_fov,
            multiscale_step: defaults.multiscale_step,
            epoch_proper_motion_year: defaults.epoch_proper_motion_year,
            catalog_nside: defaults.catalog_nside,
        }
    }

    /// The configuration handed to tetra3.
    pub fn config(&self) -> GenerateDatabaseConfig {
        GenerateDatabaseConfig {
            max_fov_deg: self.max_fov_deg,
            min_fov_deg: Some(self.min_fov_deg),
            star_max_magnitude: self.star_max_magnitude,
            pattern_max_error: self.pattern_max_error,
            lattice_field_oversampling: self.lattice_field_oversampling,
            patterns_per_lattice_field: self.patterns_per_lattice_field,
            verification_stars_per_fov: self.verification_stars_per_fov,
            multiscale_step: self.multiscale_step,
            epoch_proper_motion_year: self.epoch_proper_motion_year,
            catalog_nside: self.catalog_nside,
        }
    }

    /// Checks the parameters with tetra3's own rules (among them `0 < min_fov_deg <= max_fov_deg
    /// < 180`), so that they are refused before the catalogue is read rather than during the
    /// generation.
    pub fn validate(&self) -> Result<(), String> {
        self.config().validate().map_err(|error| error.to_string())
    }
}
