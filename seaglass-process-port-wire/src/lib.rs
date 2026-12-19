#![forbid(unsafe_code)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
        tigerstyle::function_length,
        tigerstyle::too_many_parameters,
        tigerstyle::assertion_density,
        tigerstyle::renamed_imports,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::ambiguous_params,
        tigerstyle::numeric_units,
        tigerstyle::borrowed_argument_types,
        tigerstyle::fallible_int_fallback,
        tigerstyle::sentinel_fallback,
        tigerstyle::catch_all_on_enum,
        tigerstyle::no_panic,
        tigerstyle::usize_in_public_api,
        tigerstyle::bool_naming,
        tigerstyle::multi_lock_ordering,
        tigerstyle::raw_arithmetic_overflow,
        reason = "wire protocol crate preserves canonical ABI/process-port compatibility surfaces"
    )
)]

//! Minimal-dependency canonical wire DTOs for the `seaglass.process-port.v1` protocol.
//!
//! This crate is vendor-agnostic and intentionally depends only on `serde`,
//! `serde_json`, and `blake3` so both `seaglass-registry-model` and external
//! out-of-process provider ports share one single source of truth.

pub mod types;
pub mod wire;

pub use types::*;
pub use wire::*;
