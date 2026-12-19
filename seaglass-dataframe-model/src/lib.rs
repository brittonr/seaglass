#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::non_trait_imports,
        tigerstyle::usize_in_public_api,
        tigerstyle::path_segment_repetition,
        reason = "DataFrame model mirrors Polars shapes and table-operation compatibility APIs"
    )
)]
//! Polars-backed DataFrame model and collection boundary for Seaglass.
//!
//! This crate owns shared DataFrame wrappers, helper types, and the explicit
//! in-memory collection adapter. Polars dependencies remain visible here
//! instead of leaking through unrelated model crates.
#[path = "csv/formula.rs"]
pub mod csv_formula;

#[path = "dataframe/conversions.rs"]
pub mod dataframe_conversions;
#[path = "dataframe/helpers.rs"]
pub mod dataframe_helpers;
#[path = "polars/engine.rs"]
pub mod polars_engine;
#[path = "shared/df.rs"]
mod pointer;
pub mod shared_df {
    pub use crate::pointer::*;
}
#[path = "table/operations.rs"]
pub mod table_operations;
#[path = "tabular/export.rs"]
pub mod tabular_export;
