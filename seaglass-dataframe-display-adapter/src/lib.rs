#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        reason = "the adapter compiles reviewed patched Polars modules and preserves bounded compatibility module names during services retirement"
    )
)]
// r[impl type-relocation.services-bucket-decomposition-completion]
// r[impl type-relocation.services-bucket-decomposition-completion.scenario.owner-map]
// r[impl type-relocation.services-bucket-decomposition-completion.scenario.core-shell]
// r[impl type-relocation.services-bucket-decomposition-completion.scenario.compatibility]
// r[impl type-relocation.services-bucket-decomposition-completion.scenario.failure]
//! Polars-backed adapter for Seaglass display and column profile facts.
//!
//! Pure display policy remains in `seaglass-display-model`. This crate owns
//! concrete DataFrame extraction and conversion at the backend boundary.

pub mod dataframe;

pub use dataframe::display::{TableData, ViewportData};
pub use dataframe::{
    column_profiles_from_dataframe, column_profiles_from_runtime_table, DataFrameDisplayService,
    DataFrameExtractor,
    DataFrameFormatter, DataFrameProfileError, DisplayConfig,
};
