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
        reason = "registry metadata model preserves ABI/plugin compatibility surfaces during Tiger Style rollout"
    )
)]

//! Transformation registry metadata model types for Seaglass.
//!
//! This crate is the canonical home for parameter and transformation metadata
//! shared by transformations, Nickel contract generation, validation, plugins,
//! and future transform-registry behavior.

pub mod abi;
pub mod limits;
pub mod metadata;
/// Name suggestions live in the kernel so every crate can share them without this crate.
pub use seaglass_kernel::suggest;

// Compatibility facade for existing broad imports. New production callers should
// prefer explicit owners such as `abi`, `metadata::transform`,
// `metadata::parameters`, `metadata::hints`, or `limits`.
pub use abi::*;
pub use limits::*;
pub use metadata::*;
