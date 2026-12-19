//! ConditionalSplit transformation — partitions a DataFrame into matched and unmatched rows.
//!
//! Functional core: the registry entry produces a boolean mask `Expr` from the
//! `where_clause` (same parser as Filter). The executor is responsible for
//! applying the mask to produce two DataFrames and storing them on the node.

use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_types::registry::TransformationDefinition;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Registry entry for ConditionalSplit.
///
/// The `execute` method returns a boolean mask expression — identical to Filter.
/// The split into two DataFrames happens in the executor, not here.
pub struct ConditionalSplitTransformation;

impl TransformationDefinition for ConditionalSplitTransformation {
    fn metadata(&self) -> seaglass_registry_model::TransformationMetadata {
        seaglass_registry_model::TransformationMetadata {
            name: "ConditionalSplit".to_string(),
            category: seaglass_registry_model::TransformationCategory::Data,
            description: "Split rows into matched and unmatched branches based on a condition"
                .to_string(),
            parameters: vec![
                seaglass_registry_model::ParameterDef {
                    name: "where_clause".to_string(),
                    param_type: seaglass_registry_model::ParameterType::String,
                    required: true,
                    default_value: None,
                    description:
                        "SQL-like condition. Matching rows go to primary output; rest to unmatched."
                            .to_string(),
                    validation: None,
                    ui_hint: seaglass_registry_model::UiHint::SqlAutocomplete,
                },
                seaglass_registry_model::ParameterDef {
                    name: "label_matched".to_string(),
                    param_type: seaglass_registry_model::ParameterType::String,
                    required: false,
                    default_value: Some("matched".to_string()),
                    description: "Display label for the matched branch".to_string(),
                    validation: None,
                    ui_hint: seaglass_registry_model::UiHint::TextField,
                },
                seaglass_registry_model::ParameterDef {
                    name: "label_unmatched".to_string(),
                    param_type: seaglass_registry_model::ParameterType::String,
                    required: false,
                    default_value: Some("unmatched".to_string()),
                    description: "Display label for the unmatched branch".to_string(),
                    validation: None,
                    ui_hint: seaglass_registry_model::UiHint::TextField,
                },
            ],
            output_modes: vec![seaglass_registry_model::RegistryOutputMode::Filter],
            examples: vec![seaglass_registry_model::Example {
                input: "status: active/inactive rows".to_string(),
                params: HashMap::from([(
                    "condition".to_string(),
                    "status = 'active'".to_string(),
                )]),
                output: "Matched rows to primary output, unmatched to secondary".to_string(),
                description: Some(
                    "Example: where_clause = \"status = 'active'\" splits active from inactive"
                        .to_string(),
                ),
            }],
            validation_rules: vec![],
            performance_hints: seaglass_registry_model::PerformanceHints {
                complexity: seaglass_registry_model::ComputationalComplexity::Linear,
                parallel_safe: true,
                cache_friendly: true,
                execution_time: seaglass_registry_model::ExecutionTimeCategory::Fast,
                io_bound: false,
            },
            memory_hints: seaglass_registry_model::MemoryHints {
                base_overhead_per_row: 8,
                temporary_overhead_factor: 1.0,
                streaming_friendly: true,
                memory_pressure: seaglass_registry_model::MemoryPressure::Low,
                cache_intermediate: false,
            },
        }
    }

    fn execute(
        &self,
        args: &seaglass_registry_model::TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        // Same logic as Filter — produce a boolean mask expression
        if let Some(where_clause) = &args.where_clause {
            if where_clause.trim().is_empty() {
                return Err(seaglass_types::errors::SchemaError::ExpressionParseError(
                    "ConditionalSplit requires a non-empty condition".to_string(),
                ));
            }
            let adapter = seaglass_sql::WhereClauseAdapter::new();
            return adapter.parse_where_clause(where_clause).map_err(|e| {
                seaglass_types::errors::SchemaError::ExpressionParseError(e.to_string())
            });
        }

        Err(seaglass_types::errors::SchemaError::ExpressionParseError(
            "ConditionalSplit requires a where_clause parameter".to_string(),
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), seaglass_types::errors::ParamValidationError> {
        use seaglass_types::errors::ParamValidationError;
        reject_unknown_split_params(params)?;
        let condition = params
            .get("condition")
            .filter(|text| !text.trim().is_empty());
        let alias = params
            .get("where_clause")
            .filter(|text| !text.trim().is_empty());
        if condition.is_some() && alias.is_some() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "where_clause".to_string(),
                message: "cannot be combined with 'condition'; set only one of them".to_string(),
            });
        }
        if condition.is_none() && alias.is_none() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "condition".to_string(),
                message: "is required (params.condition, or params.where_clause from T.conditional_split)"
                    .to_string(),
            });
        }
        Ok(())
    }
}

fn reject_unknown_split_params(
    params: &HashMap<String, String>,
) -> Result<(), seaglass_types::errors::ParamValidationError> {
    let allowed = [
        "condition",
        "where_clause",
        "label_matched",
        "label_unmatched",
    ];
    if let Some(key) = params
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        return Err(seaglass_types::errors::ParamValidationError::InvalidParameter {
            parameter: key.clone(),
            message: "unknown parameter".to_string(),
        });
    }
    Ok(())
}

/// Name of the single-column frame holding the evaluated split condition.
const SPLIT_MASK_COLUMN: &str = "__split_mask__";

/// Pure function: split a DataFrame into matched and unmatched based on a boolean mask.
///
/// Returns `(matched, unmatched)`. The union of both equals the input:
/// `matched.height() + unmatched.height() == df.height()`.
/// Null evaluations go to unmatched. The condition is evaluated once; both
/// outputs keep the input columns, dtypes, and relative row order.
pub fn apply_conditional_split(
    df: &DataFrame,
    condition_expr: Expr,
) -> Result<(DataFrame, DataFrame), seaglass_types::errors::SchemaError> {
    if df.height() == 0 {
        return Ok((df.clone(), df.clone()));
    }

    let mask_df = df
        .clone()
        .lazy()
        .select([condition_expr.alias(SPLIT_MASK_COLUMN)])
        .collect_in_memory()
        .map_err(|e| {
            seaglass_types::errors::SchemaError::ExpressionParseError(format!(
                "Failed to evaluate split condition: {e}"
            ))
        })?;

    let mask_series = mask_df.column(SPLIT_MASK_COLUMN).map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Failed to extract split mask: {e}"
        ))
    })?;

    let mask = mask_series.bool().map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Split condition did not produce boolean result: {e}"
        ))
    })?;

    // Matched: rows where mask is true (nulls go to unmatched)
    let matched = df.filter(mask).map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Failed to filter matched rows: {e}"
        ))
    })?;

    // Unmatched: rows where mask is false or null — `NOT mask` with nulls as true
    let inv_mask = (!mask).fill_null_with_values(true).map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Failed to invert split mask: {e}"
        ))
    })?;
    let unmatched = df.filter(&inv_mask).map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Failed to filter unmatched rows: {e}"
        ))
    })?;

    debug_assert_eq!(
        matched.height().saturating_add(unmatched.height()),
        df.height(),
        "ConditionalSplit: row count mismatch after split"
    );

    Ok((matched, unmatched))
}

#[cfg(test)]
mod tests;
