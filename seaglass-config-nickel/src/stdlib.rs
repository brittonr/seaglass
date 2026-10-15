//! Embedded Nickel standard library for Seaglass users.
//!
//! These files provide reusable transformation helpers and pipeline patterns.
//! They are embedded via `include_str!` so they work on both native and WASM
//! without filesystem access.

/// Transformation helper functions (upper, lower, trim, indexed, etc.)
pub const TRANSFORMS: &str = include_str!("stdlib/transforms.ncl");

/// Common pipeline patterns (pipeline skeleton, node builders, CSV I/O).
pub const PATTERNS: &str = include_str!("stdlib/patterns.ncl");

/// Mapping document helpers (rename, split, value_map, concat, etc.)
pub const MAPPINGS: &str = include_str!("stdlib/mappings.ncl");

/// Validation rule helpers (not_null, regex, range, unique, etc.)
pub const VALIDATIONS: &str = include_str!("stdlib/validations.ncl");

/// Multi-step transform composition recipes (normalize_phone, clean_address, etc.)
pub const RECIPES: &str = include_str!("stdlib/recipes.ncl");

/// Finance domain validation helpers (GL accounts, amounts, balancing).
pub const VALIDATIONS_FINANCE: &str = include_str!("stdlib/validations_finance.ncl");

// -- Presets -----------------------------------------------------------------

/// Data cleaning preset — trim + normalize + uppercase per column.
pub const PRESET_DATA_CLEANING: &str = include_str!("presets/data_cleaning.ncl");

/// CSV to Parquet conversion preset.
pub const PRESET_CSV_TO_PARQUET: &str = include_str!("presets/csv_to_parquet.ncl");

/// Field mapping (rename columns) preset.
pub const PRESET_FIELD_MAPPING: &str = include_str!("presets/field_mapping.ncl");

// -- Environment overlays ---------------------------------------------------

/// Development environment overlay.
pub const ENV_DEVELOPMENT: &str = include_str!("environments/development.ncl");

/// Production environment overlay.
pub const ENV_PRODUCTION: &str = include_str!("environments/production.ncl");
