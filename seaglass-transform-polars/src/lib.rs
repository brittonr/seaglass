#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Polars-backed transformation execution adapters.
//!
//! This crate owns backend-specific expression dispatch and SQL lowering while
//! metadata-only registry mechanics live in `seaglass-transform-registry`.

pub mod contracts;
pub mod data_registry;
pub mod dispatch;
pub mod errors;
#[macro_use]
pub mod macros;
pub mod generated {
    pub mod macros;
}
pub mod implementations;
pub mod lowering;
pub mod numeric {
    pub mod owner;
    pub mod macros {
        pub use crate::generated::macros::*;
    }
}
pub mod parameters;
pub mod registry;

pub mod data_param_contracts {
    pub use crate::contracts::*;
}

pub mod error_utils {
    pub use crate::errors::*;
}

pub mod execution {
    pub use crate::dispatch::*;
}

pub mod sql {
    pub use crate::lowering::*;
}

/// Compatibility namespace for the former physical macro module.
pub mod transformation_macro {}

pub mod numeric_macro_registry {
    pub use crate::generated::macros::*;
}

pub mod numeric_owner {
    pub use crate::numeric::owner::*;
}

pub mod parameter_validator {
    pub use crate::parameters::*;
}

pub mod execution_owner {
    pub use crate::dispatch::{
        available_names_from_metadata, build_transformation_args,
        execute_transformation_expr_with_resolver, execute_transformation_with_args_and_resolver,
        did_you_mean, format_missing_transformation_details, validate_execution_inputs, AvailableNamesResult,
        TransformationLookupResult,
    };
}

pub use execution_owner::{
    available_names_from_metadata, build_transformation_args,
    execute_transformation_expr_with_resolver, execute_transformation_with_args_and_resolver,
    did_you_mean, format_missing_transformation_details, validate_execution_inputs, AvailableNamesResult,
    TransformationLookupResult,
};
pub use lowering::{parse_sql_to_polars, parse_sql_to_polars_at};

pub use polars::prelude::Expr;
pub use seaglass_registry_model::TransformationArgs;
pub use seaglass_types::registry::{
    ArcTransformation, BoxedTransformation, TransformationDefinition,
};
