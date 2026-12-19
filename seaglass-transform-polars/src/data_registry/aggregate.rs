//! Functional core: aggregate transformation
//!
//! # Why This Module Exists
//!
//! Aggregation is a fundamental ETL operation that transforms row-level data into
//! summary statistics. This module provides a single, flexible transformation that
//! handles all grouping and aggregation needs.
//!
//! # Why Not Separate GroupBy and Aggregate?
//!
//! Some systems split these into two operations. We combined them because:
//! 1. In ETL, you almost always need both together
//! 2. A single operation simplifies pipeline configuration
//! 3. Polars optimizes grouped aggregations better than separate operations
//!
//! If you need grouping without aggregation, use a no-op aggregation like COUNT.
//!
//! # Why JSON for Aggregation Specifications?
//!
//! Each aggregation needs three pieces of information:
//! - `column`: Which column to aggregate
//! - `function`: What aggregation to apply (sum, avg, etc.)
//! - `alias`: What to name the result column
//!
//! JSON objects naturally represent this triple, and arrays of objects support
//! multiple aggregations in a single pass over the data.
//!
//! # Performance Considerations (Napkin Math)
//!
//! Aggregation is typically O(n) where n = row count:
//! - Each row is hashed to find its group: ~10ns per row
//! - Aggregation updates are O(1) per row
//! - Memory scales with group count, not row count
//!
//! For 1M rows with 10K groups:
//! - Processing: 1M * 10ns = 10ms
//! - Memory: 10K groups * ~100 bytes = ~1MB
//!
//! Aggregation dramatically reduces data volume, making it ideal early in pipelines.

use crate::registry::*;
use polars::prelude::*;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "contract errors form a closed adapter boundary whose variants are covered by positive and negative registry tests"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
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

/// Aggregate transformation - group and aggregate data.
///
/// # Why Require Aliases?
///
/// Every aggregation must specify an alias for its output column. This is mandatory
/// (not auto-generated) because:
///
/// 1. **Explicitness**: Pipeline files document the exact output schema
/// 2. **Stability**: Auto-generated names (e.g., "amount_sum") could change between versions
/// 3. **Clarity**: Users choose names meaningful to their domain ("total_revenue" vs "amount_sum")
///
/// # Why Validate Functions Upfront?
///
/// We validate that aggregation functions are in our supported list before execution.
/// This catches typos like "suM" or "average" at configuration time, not when the
/// pipeline runs against production data.
pub struct AggregateTransformation;

impl TransformationDefinition for AggregateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Aggregate".to_string(),
            category: TransformationCategory::Data,
            description: "Group data and apply aggregate functions like SUM, COUNT, AVG".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "group_by".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Columns to group by (JSON array, e.g., [\"company\", \"department\"])".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
                ParameterDef {
                    name: "aggregations".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Aggregations to apply (JSON array of objects with column, function, alias)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextArea,
                },
            ],
            output_modes: vec![OutputMode::Replace], // Creates new schema
            examples: vec![
                Example {
                    input: "company: A, dept: Sales, amount: 100\ncompany: A, dept: Sales, amount: 200\ncompany: B, dept: IT, amount: 150".to_string(),
                    params: {
                        let mut map = std::collections::HashMap::new();
                        map.insert("group_by".to_string(), r#"["company", "dept"]"#.to_string());
                        map.insert("aggregations".to_string(), r#"[{"column": "amount", "function": "sum", "alias": "total_amount"}, {"column": "*", "function": "count", "alias": "count"}]"#.to_string());
                        map
                    },
                    output: "company: A, dept: Sales, total_amount: 300, count: 2\ncompany: B, dept: IT, total_amount: 150, count: 1".to_string(),
                    description: Some("Group by company and department, sum amounts".to_string()),
                },
                Example {
                    input: "category: Electronics, price: 99.99\ncategory: Electronics, price: 149.99\ncategory: Books, price: 19.99".to_string(),
                    params: {
                        let mut map = std::collections::HashMap::new();
                        map.insert("group_by".to_string(), r#"["category"]"#.to_string());
                        map.insert("aggregations".to_string(), r#"[{"column": "price", "function": "avg", "alias": "avg_price"}, {"column": "price", "function": "min", "alias": "min_price"}, {"column": "price", "function": "max", "alias": "max_price"}]"#.to_string());
                        map
                    },
                    output: "category: Electronics, avg_price: 124.99, min_price: 99.99, max_price: 149.99\ncategory: Books, avg_price: 19.99, min_price: 19.99, max_price: 19.99".to_string(),
                    description: Some("Calculate price statistics by category".to_string()),
                },
            ],
            validation_rules: vec![],
            performance_hints: PerformanceHints {
                complexity: ComputationalComplexity::Linear,
                parallel_safe: true,
                cache_friendly: true,
                execution_time: ExecutionTimeCategory::Fast,
                io_bound: false,
            },
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(
        &self,
        _args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        // Aggregation fundamentally changes the DataFrame shape.
        // It requires DataFrame::group_by().agg() which cannot be expressed
        // as a column expression. The executor handles the actual grouping.
        Ok(lit(true))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if let Some(key) = params
            .keys()
            .find(|key| !["group_by", "aggregations"].contains(&key.as_str()))
        {
            return Err(ParamValidationError::InvalidParameter {
                parameter: key.clone(),
                message: "unknown parameter".to_string(),
            });
        }
        crate::contracts::parse_aggregate_params(params)
            .map(|_| ())
            .map_err(validation_param_error)
    }
}
