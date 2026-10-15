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
                params: HashMap::new(),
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
        _params: &HashMap<String, String>,
    ) -> Result<(), seaglass_types::errors::ParamValidationError> {
        // where_clause comes from TransformationArgs, not params
        Ok(())
    }
}

/// Pure function: split a DataFrame into matched and unmatched based on a boolean mask.
///
/// Returns `(matched, unmatched)`. The union of both equals the input:
/// `matched.height() + unmatched.height() == df.height()`.
/// Null evaluations go to unmatched.
pub fn apply_conditional_split(
    df: &DataFrame,
    condition_expr: Expr,
) -> Result<(DataFrame, DataFrame), seaglass_types::errors::SchemaError> {
    if df.height() == 0 {
        return Ok((df.clone(), df.clone()));
    }

    let lazy = df.clone().lazy();

    // Evaluate the condition to get a boolean mask
    let mask_df = lazy
        .clone()
        .select([condition_expr.clone().alias("__split_mask__")])
        .collect_in_memory()
        .map_err(|e| {
            seaglass_types::errors::SchemaError::ExpressionParseError(format!(
                "Failed to evaluate split condition: {e}"
            ))
        })?;

    let mask_series = mask_df.column("__split_mask__").map_err(|e| {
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

    // Unmatched: rows where mask is false or null
    // Invert via lazy expression to avoid missing `apply_generic`
    let inverted_df = lazy
        .select([condition_expr
            .not()
            .fill_null(lit(true))
            .alias("__split_inv__")])
        .collect_in_memory()
        .map_err(|e| {
            seaglass_types::errors::SchemaError::ExpressionParseError(format!(
                "Failed to invert split mask: {e}"
            ))
        })?;
    let inv_series = inverted_df.column("__split_inv__").map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Failed to extract inverted mask: {e}"
        ))
    })?;
    let inv_mask = inv_series.bool().map_err(|e| {
        seaglass_types::errors::SchemaError::ExpressionParseError(format!(
            "Inverted mask not boolean: {e}"
        ))
    })?;
    let unmatched = df.filter(inv_mask).map_err(|e| {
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
