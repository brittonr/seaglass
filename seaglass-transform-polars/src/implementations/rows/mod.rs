//! Functional core: pure data operation transformation logic

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

// Import transformations from data_registry to avoid duplication.
// The data_registry versions have more thorough validation.
pub use crate::data_registry::AggregateTransformation;
pub use crate::data_registry::SqlQueryTransformation;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "contract errors form a closed adapter boundary whose variants are covered by positive and negative row-operation tests"
    )
)]
fn reject_unknown_row_params(
    params: &HashMap<String, String>,
    allowed: &[&str],
) -> Result<(), ParamValidationError> {
    if let Some(key) = params
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        return Err(ParamValidationError::InvalidParameter {
            parameter: key.clone(),
            message: "unknown parameter".to_string(),
        });
    }
    Ok(())
}

fn schema_param_error(error: crate::contracts::DataParamContractError) -> SchemaError {
    match error {
        crate::contracts::DataParamContractError::MissingParameter { parameter } => {
            SchemaError::MissingParameter {
                transformation: "DataOperation".to_string(),
                parameter,
            }
        }
        crate::contracts::DataParamContractError::InvalidParameter { parameter, reason } => {
            SchemaError::InvalidParameterValue {
                parameter,
                value: String::new(),
                reason,
            }
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "contract errors form a closed adapter boundary whose variants are covered by positive and negative row-operation tests"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this adapter moves allocation-backed error values"
    )
)]
fn validation_param_error(error: crate::contracts::DataParamContractError) -> ParamValidationError {
    match error {
        crate::contracts::DataParamContractError::MissingParameter { parameter } => {
            ParamValidationError::MissingParameter(parameter)
        }
        crate::contracts::DataParamContractError::InvalidParameter { parameter, reason } => {
            ParamValidationError::InvalidParameter {
                parameter,
                message: reason,
            }
        }
    }
}

// Filter transformation - filter rows based on conditions
include!("transforms/filter.rs");
include!("transforms/sort.rs");
include!("transforms/deduplicate.rs");
include!("transforms/fill.rs");
include!("transforms/sum.rs");
include!("transforms/count.rs");
include!("transforms/average.rs");
include!("transforms/group.rs");
include!("transforms/minimum.rs");
include!("transforms/maximum.rs");

pub fn data_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("Filter", Box::new(FilterTransformation)),
        ("Sort", Box::new(SortTransformation)),
        ("Deduplicate", Box::new(DeduplicateTransformation)),
        ("FillNull", Box::new(FillNullTransformation)),
        ("Sum", Box::new(SumTransformation)),
        ("Count", Box::new(CountTransformation)),
        ("Average", Box::new(AverageTransformation)),
        ("Min", Box::new(MinTransformation)),
        ("Max", Box::new(MaxTransformation)),
        ("GroupBy", Box::new(GroupByTransformation)),
        ("Aggregate", Box::new(AggregateTransformation)),
        ("SqlQuery", Box::new(SqlQueryTransformation)),
        ("ComputedColumn", Box::new(ComputedColumnTransformation)),
        ("Join", Box::new(JoinTransformation)),
        (
            "ValueMapExpr",
            Box::new(value_map_expr::ValueMapExprTransformation),
        ),
    ]
}

// mapping.rs stays in seaglass-core (depends on core::mapping module)
pub mod expressions;
pub mod records;
pub mod relations;
pub mod substitution;

pub mod computed_column {
    pub use super::expressions::*;
}

pub mod join {
    pub use super::relations::*;
}

pub mod mapping_io {
    pub use super::records::*;
}

pub mod value_map_expr {
    pub use super::substitution::*;
}

pub use expressions::ComputedColumnTransformation;
pub use relations::JoinTransformation;
pub use substitution::ValueMapExprTransformation;
