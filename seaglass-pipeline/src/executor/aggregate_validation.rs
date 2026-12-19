//! Aggregate validation execution logic for GROUP BY expressions.
//!
//! Evaluates parsed aggregate expressions against DataFrames via Polars,
//! then collects validation errors mapped back to individual rows.
//! GROUP BY validation uses Polars `group_by_stable`, so aggregate diagnostic
//! groups follow first-seen input group order instead of hash iteration order.
//!
//! The parsing phase lives in `aggregate_parser`.

pub use super::aggregate_parser::contains_aggregate_expression;
use super::aggregate_parser::{
    parse_aggregate_validation, AggregateExpr, CompOp, ParsedAggregateValidation,
};
use crate::executor::ExecutorError;
use crate::validation::ValidationErrorRecord;
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_types::pipeline::validation_item::Validation;
use std::collections::HashMap;

/// Maximum number of aggregate result groups to process.
const MAX_AGGREGATE_RESULTS: usize = 10_000;
const EXPECTED_AGGREGATE_VALUE_COUNT: usize = 4;

/// Inputs for running one aggregate validation against a node output.
pub struct AggregateValidationRequest<'a> {
    /// DataFrame being validated.
    pub df: &'a SharedDataFrame,
    /// Validation definition containing the aggregate expression and message metadata.
    pub validation: &'a Validation,
    /// Node identity used for error records.
    pub node: AggregateValidationNode<'a>,
}

/// Named node identity for aggregate validation diagnostics.
pub struct AggregateValidationNode<'a> {
    /// Stable node id.
    pub id: &'a str,
    /// Display node name.
    pub name: &'a str,
}

// ── Aggregate evaluation ─────────────────────────────────────────────

/// Evaluate an aggregate expression against a DataFrame, returning a result
/// DataFrame with group columns, aggregate value columns, and a
/// `validation_result` boolean column.
fn evaluate_parsed_validation(
    parsed: &ParsedAggregateValidation,
    df: &SharedDataFrame,
) -> Result<DataFrame, ExecutorError> {
    match parsed {
        ParsedAggregateValidation::Comparison { left, op, right } => {
            evaluate_aggregate_comparison(left, *op, right, df)
        }
        ParsedAggregateValidation::LiteralComparison {
            aggregate,
            op,
            literal,
        } => evaluate_literal_comparison(aggregate, *op, *literal, df),
        ParsedAggregateValidation::ReverseLiteralComparison {
            literal,
            op,
            aggregate,
        } => evaluate_literal_comparison(aggregate, op.reverse(), *literal, df),
        ParsedAggregateValidation::Standalone(agg) => evaluate_standalone_aggregate(agg, df),
    }
}

/// Evaluate `AGG(col) GROUP BY cols OP AGG(col) GROUP BY cols`.
fn evaluate_aggregate_comparison(
    left: &AggregateExpr,
    op: CompOp,
    right: &AggregateExpr,
    df: &SharedDataFrame,
) -> Result<DataFrame, ExecutorError> {
    debug_assert!(!left.column.is_empty(), "left aggregate requires a column");
    debug_assert!(
        !right.column.is_empty(),
        "right aggregate requires a column"
    );

    if left.group_by != right.group_by {
        return Err(ExecutorError::ValidationFailed(
            "Cannot compare aggregates with different GROUP BY columns".to_string(),
        ));
    }

    let left_alias = format!("{}_left", left.function.result_alias());
    let right_alias = format!("{}_right", right.function.result_alias());

    let left_agg = build_agg_expr(left).alias(&left_alias);
    let right_agg = build_agg_expr(right).alias(&right_alias);

    let group_cols: Vec<&str> = left.group_by.iter().map(String::as_str).collect();

    let aggregated = df
        .as_ref()
        .clone()
        .lazy()
        .group_by_stable(&group_cols)
        .agg([left_agg, right_agg])
        .with_column(
            op.apply(col(&left_alias), col(&right_alias))
                .alias("validation_result"),
        )
        .collect_in_memory()
        .map_err(|e| {
            ExecutorError::ValidationFailed(format!("Failed to evaluate aggregate comparison: {e}"))
        })?;

    Ok(aggregated)
}

/// Evaluate `AGG(col) GROUP BY cols OP literal`.
fn evaluate_literal_comparison(
    aggregate: &AggregateExpr,
    op: CompOp,
    literal: f64,
    df: &SharedDataFrame,
) -> Result<DataFrame, ExecutorError> {
    debug_assert!(!aggregate.column.is_empty(), "aggregate requires a column");
    debug_assert!(literal.is_finite(), "aggregate literal must be finite");

    let value_alias = aggregate.function.result_alias();
    let agg_expr = build_agg_expr(aggregate).alias(value_alias);

    let group_cols: Vec<&str> = aggregate.group_by.iter().map(String::as_str).collect();

    let aggregated = df
        .as_ref()
        .clone()
        .lazy()
        .group_by_stable(&group_cols)
        .agg([agg_expr])
        .with_column(
            op.apply(col(value_alias), lit(literal))
                .alias("validation_result"),
        )
        .collect_in_memory()
        .map_err(|e| {
            ExecutorError::ValidationFailed(format!(
                "Failed to evaluate aggregate with literal comparison: {e}"
            ))
        })?;

    Ok(aggregated)
}

/// Evaluate standalone `AGG(col) GROUP BY cols` — always passes.
fn evaluate_standalone_aggregate(
    aggregate: &AggregateExpr,
    df: &SharedDataFrame,
) -> Result<DataFrame, ExecutorError> {
    let value_alias = aggregate.function.result_alias();
    let agg_expr = build_agg_expr(aggregate).alias(value_alias);

    let group_cols: Vec<&str> = aggregate.group_by.iter().map(String::as_str).collect();

    let aggregated = df
        .as_ref()
        .clone()
        .lazy()
        .group_by_stable(&group_cols)
        .agg([agg_expr])
        .with_column(lit(true).alias("validation_result"))
        .collect_in_memory()
        .map_err(|e| {
            ExecutorError::ValidationFailed(format!("Failed to evaluate standalone aggregate: {e}"))
        })?;

    Ok(aggregated)
}

/// Build a Polars aggregate expression from an AggregateExpr.
fn build_agg_expr(agg: &AggregateExpr) -> Expr {
    if agg.column == "*" {
        len()
    } else {
        agg.function.apply(col(&agg.column))
    }
}

/// Extract group columns from a parsed validation.
fn get_group_columns(parsed: &ParsedAggregateValidation) -> Vec<String> {
    match parsed {
        ParsedAggregateValidation::Comparison { left, .. } => left.group_by.clone(),
        ParsedAggregateValidation::LiteralComparison { aggregate, .. } => {
            aggregate.group_by.clone()
        }
        ParsedAggregateValidation::ReverseLiteralComparison { aggregate, .. } => {
            aggregate.group_by.clone()
        }
        ParsedAggregateValidation::Standalone(agg) => agg.group_by.clone(),
    }
}

// ── Result collection ────────────────────────────────────────────────

/// Context for collecting aggregate validation results.
struct AggregateResultContext<'a> {
    df: &'a SharedDataFrame,
    result_df: &'a DataFrame,
    validation: &'a Validation,
    expression: &'a str,
    node_id: &'a str,
    node_name: &'a str,
    group_columns: Vec<String>,
}

struct AggregateErrorBuildContext<'a> {
    validation: &'a Validation,
    expression: &'a str,
    node_id: &'a str,
    node_name: &'a str,
}

/// Collect validation errors from an aggregate result DataFrame.
fn collect_aggregate_results(
    ctx: AggregateResultContext<'_>,
) -> Result<Vec<ValidationErrorRecord>, ExecutorError> {
    debug_assert!(
        ctx.result_df.height() <= MAX_AGGREGATE_RESULTS,
        "aggregate result count must stay bounded"
    );
    debug_assert!(!ctx.node_id.is_empty(), "aggregate results require node id");

    let result_col = ctx.result_df.column("validation_result").map_err(|_| {
        ExecutorError::ValidationFailed(format!(
            "Aggregate validation did not produce expected validation_result column. \
             Available columns: {:?}",
            ctx.result_df.get_column_names()
        ))
    })?;

    let result_bool = result_col.bool().map_err(|e| {
        ExecutorError::ValidationFailed(format!("Validation result is not boolean: {e}"))
    })?;

    let mut errors = Vec::with_capacity(ctx.result_df.height());
    let build_ctx = AggregateErrorBuildContext {
        validation: ctx.validation,
        expression: ctx.expression,
        node_id: ctx.node_id,
        node_name: ctx.node_name,
    };

    for (group_index, valid) in result_bool.iter().enumerate() {
        if valid != Some(false) {
            continue;
        }

        let (group_values, filter_exprs) =
            extract_group_values(ctx.result_df, &ctx.group_columns, group_index)?;

        let affected_rows = find_affected_rows(ctx.df, filter_exprs)?;

        let aggregate_values =
            extract_aggregate_values(ctx.result_df, &ctx.group_columns, group_index)?;

        let error = build_aggregate_error(
            &build_ctx,
            group_values.clone(),
            affected_rows.clone(),
            aggregate_values,
        );

        errors.push(error);
    }

    Ok(errors)
}

/// Extract group column values and build filter expressions for a specific group.
fn extract_group_values(
    result_df: &DataFrame,
    group_columns: &[String],
    group_index: usize,
) -> Result<(HashMap<String, String>, Vec<Expr>), ExecutorError> {
    debug_assert!(!group_columns.is_empty(), "group columns must not be empty");
    if group_columns.is_empty() {
        return Err(ExecutorError::ValidationFailed(
            "Aggregate validation result is missing GROUP BY columns".to_string(),
        ));
    }
    if group_index >= result_df.height() {
        return Err(ExecutorError::ValidationFailed(format!(
            "Aggregate validation group index {group_index} exceeds result row count {}",
            result_df.height()
        )));
    }

    let mut group_values = HashMap::with_capacity(group_columns.len());
    let mut filter_exprs = Vec::with_capacity(group_columns.len());

    for col_name in group_columns {
        let series = result_df.column(col_name).map_err(|_| {
            ExecutorError::ValidationFailed(format!(
                "Aggregate validation result is missing GROUP BY column '{col_name}'. \
                 Available columns: {:?}",
                result_df.get_column_names()
            ))
        })?;
        let value = series.get(group_index).map_err(|error| {
            ExecutorError::ValidationFailed(format!(
                "Failed to read GROUP BY column '{col_name}' at aggregate result row \
                 {group_index}: {error}"
            ))
        })?;

        let value_str = format!("{value}");
        let clean_value = if series.dtype() == &DataType::String {
            value_str.trim_matches('"').to_string()
        } else {
            value_str
        };

        group_values.insert(
            col_name.clone(),
            super::validation::reportable_cell(col_name, clean_value),
        );
        // Match source rows with a literal of the key's own type, so integer, float,
        // boolean, and date groups compare correctly, and a missing key matches the
        // rows whose key is missing.
        let key = Scalar::new(series.dtype().clone(), value.into_static());
        filter_exprs.push(col(col_name).eq_missing(lit(key)));
    }

    Ok((group_values, filter_exprs))
}

/// Find all rows in the original DataFrame that belong to a failed group.
fn find_affected_rows(
    df: &SharedDataFrame,
    filter_exprs: Vec<Expr>,
) -> Result<Vec<usize>, ExecutorError> {
    if filter_exprs.is_empty() {
        return Ok(vec![]);
    }

    debug_assert!(
        filter_exprs.len() <= df.width(),
        "filter expressions must map to dataframe columns"
    );
    debug_assert!(
        u32::try_from(df.height()).is_ok(),
        "row index collection expects u32 row indexes"
    );

    let filter = filter_exprs
        .into_iter()
        .reduce(|a, b| a.and(b))
        .unwrap_or_else(|| lit(true));

    let filtered = df
        .as_ref()
        .clone()
        .lazy()
        .with_row_index("_row_idx", None)
        .filter(filter)
        .collect_in_memory()
        .map_err(|e| {
            ExecutorError::ValidationFailed(format!("Failed to find affected rows: {e}"))
        })?;

    let idx_col = match filtered.column("_row_idx") {
        Ok(col) => col,
        Err(_) => return Ok(vec![]),
    };

    idx_col
        .u32()
        .map_err(|e| ExecutorError::ValidationFailed(format!("Row indices are not u32: {e}")))?
        .iter()
        .flatten()
        .map(usize::try_from)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| {
            ExecutorError::ValidationFailed(
                "Row index exceeds usize range when collecting aggregate failures".to_string(),
            )
        })
}

/// Extract aggregate column values (non-group, non-result columns) for error reporting.
fn extract_aggregate_values(
    result_df: &DataFrame,
    group_columns: &[String],
    group_index: usize,
) -> Result<HashMap<String, String>, ExecutorError> {
    debug_assert!(
        group_index < result_df.height(),
        "aggregate group index must be in bounds"
    );
    if group_index >= result_df.height() {
        return Err(ExecutorError::ValidationFailed(format!(
            "Aggregate value row index {group_index} exceeds result row count {}",
            result_df.height()
        )));
    }
    debug_assert!(
        group_columns.len() <= result_df.width(),
        "group columns must fit in aggregate result schema"
    );

    let col_names = result_df.get_column_names();
    let mut aggregate_values = HashMap::with_capacity(EXPECTED_AGGREGATE_VALUE_COUNT);

    for col_name in col_names {
        let col_name_str = col_name.to_string();
        if group_columns.contains(&col_name_str) || col_name == "validation_result" {
            continue;
        }

        let col = result_df.column(col_name).map_err(|error| {
            ExecutorError::ValidationFailed(format!(
                "Failed to read aggregate result column '{col_name}': {error}"
            ))
        })?;
        let value = col.get(group_index).map_err(|error| {
            ExecutorError::ValidationFailed(format!(
                "Failed to read aggregate result column '{col_name}' at row \
                 {group_index}: {error}"
            ))
        })?;
        aggregate_values.insert(col_name_str, format!("{value}"));
    }

    Ok(aggregate_values)
}

/// Build a ValidationErrorRecord for an aggregate validation failure.
fn build_aggregate_error(
    ctx: &AggregateErrorBuildContext<'_>,
    group_values: HashMap<String, String>,
    affected_rows: Vec<usize>,
    aggregate_values: HashMap<String, String>,
) -> ValidationErrorRecord {
    let validation_color = ctx.validation.get_display_color();

    ValidationErrorRecord::new_aggregate_level(
        crate::validation::error::AggregateLevelErrorParams {
            node_id: ctx.node_id.to_string(),
            node_name: ctx.node_name.to_string(),
            group_by_values: group_values.clone(),
            affected_rows: affected_rows.clone(),
            affected_original_rows: affected_rows,
            aggregate_values,
            condition: ctx.expression.to_string(),
            message: format_aggregate_message(ctx.validation, &group_values),
            color: validation_color.into(),
            tags: ctx.validation.tags.clone(),
        },
    )
}

// ── Public API ───────────────────────────────────────────────────────

/// Execute aggregate validation and return validation errors.
///
/// Orchestrates the three phases: parse → evaluate → collect.
pub fn execute_aggregate_validation(
    request: AggregateValidationRequest<'_>,
) -> Result<Vec<ValidationErrorRecord>, ExecutorError> {
    debug_assert!(
        !request.node.name.is_empty(),
        "validation requires node name"
    );

    let expr_str = require_aggregate_validation_expression(request.validation)?;

    // Phase 1: Parse the expression.
    let parsed = parse_aggregate_validation(expr_str)?;

    // Phase 2: Evaluate against the DataFrame.
    let result_df = evaluate_parsed_validation(&parsed, request.df)?;

    if result_df.height() > MAX_AGGREGATE_RESULTS {
        return Err(ExecutorError::ValidationFailed(format!(
            "Aggregate validation produced {} groups, exceeding limit of {}. \
             Consider using a coarser grouping strategy.",
            result_df.height(),
            MAX_AGGREGATE_RESULTS
        )));
    }

    // Phase 3: Collect errors.
    let group_columns = get_group_columns(&parsed);
    let ctx = AggregateResultContext {
        df: request.df,
        result_df: &result_df,
        validation: request.validation,
        expression: expr_str,
        node_id: request.node.id,
        node_name: request.node.name,
        group_columns,
    };

    collect_aggregate_results(ctx)
}

fn require_aggregate_validation_expression(validation: &Validation) -> Result<&str, ExecutorError> {
    let Some(expression) = validation.expression.as_deref() else {
        return Err(ExecutorError::ValidationFailed(format!(
            "Validation '{}' is enabled but missing an expression",
            validation.name
        )));
    };

    if expression.trim().is_empty() {
        return Err(ExecutorError::ValidationFailed(format!(
            "Validation '{}' is enabled but has an empty expression",
            validation.name
        )));
    }

    Ok(expression)
}

/// Format a user-friendly message for aggregate validation failures.
fn format_aggregate_message(
    validation: &Validation,
    group_values: &HashMap<String, String>,
) -> String {
    debug_assert!(
        group_values.len() <= group_values.capacity(),
        "group value map length cannot exceed capacity"
    );
    debug_assert!(
        group_values.keys().all(|key| !key.is_empty()),
        "group value keys must be non-empty"
    );

    let mut message = super::validation::validation_failure_message(validation);
    let mut sorted_group_values: Vec<_> = group_values.iter().collect();
    sorted_group_values.sort_by(|left, right| left.0.cmp(right.0));

    for (key, value) in &sorted_group_values {
        message = message.replace(&format!("{{{key}}}"), value);
    }

    if !message.contains("group") && !group_values.is_empty() {
        let group_desc = sorted_group_values
            .iter()
            .map(|(key, value)| format!("{key}: {value}"))
            .collect::<Vec<_>>()
            .join(", ");
        message = format!("{message} ({group_desc})");
    }

    message
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

    const NODE_ID: &str = "aggregate_node";
    const NODE_NAME: &str = "Aggregate Node";
    const CATEGORY_COLUMN: &str = "category";
    const AMOUNT_COLUMN: &str = "amount";

    fn validation() -> Validation {
        Validation::new(
            "aggregate validation",
            "COUNT(*) GROUP BY category > 1",
            "bad group",
        )
    }

    fn source_dataframe() -> Result<SharedDataFrame, String> {
        df![
            CATEGORY_COLUMN => ["a", "a"],
            AMOUNT_COLUMN => [1i64, 2],
        ]
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("source dataframe should build: {error}"))
    }

    fn collect_result(
        source: SharedDataFrame,
        result_df: DataFrame,
        group_columns: Vec<String>,
    ) -> Result<Vec<ValidationErrorRecord>, ExecutorError> {
        let validation = validation();
        collect_aggregate_results(AggregateResultContext {
            df: &source,
            result_df: &result_df,
            validation: &validation,
            expression: require_aggregate_validation_expression(&validation)?,
            node_id: NODE_ID,
            node_name: NODE_NAME,
            group_columns,
        })
    }

    #[test]
    fn aggregate_validation_preserves_first_seen_group_order() -> Result<(), String> {
        let source = df![
            CATEGORY_COLUMN => ["c", "a", "b", "a", "c", "b"],
            AMOUNT_COLUMN => [1i64, 2, 3, 4, 5, 6],
        ]
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("source dataframe should build: {error}"))?;
        let validation = Validation::new(
            "aggregate validation",
            "COUNT(*) GROUP BY category > 2",
            "bad group",
        );

        let errors = execute_aggregate_validation(AggregateValidationRequest {
            df: &source,
            validation: &validation,
            node: AggregateValidationNode {
                id: NODE_ID,
                name: NODE_NAME,
            },
        })
        .map_err(|error| format!("aggregate validation should execute: {error}"))?;

        assert_eq!(errors.len(), 3);

        let categories = errors
            .iter()
            .map(|error| match error {
                ValidationErrorRecord::AggregateLevel {
                    group_by_values, ..
                } => group_by_values
                    .get(CATEGORY_COLUMN)
                    .cloned()
                    .ok_or_else(|| "aggregate error should include category".to_string()),
                _ => Err("expected aggregate-level error".to_string()),
            })
            .collect::<Result<Vec<_>, _>>()?;

        assert_eq!(categories, vec!["c", "a", "b"]);
        assert!(!categories.contains(&"d".to_string()));
        Ok(())
    }

    #[test]
    fn missing_group_column_in_aggregate_result_fails_closed() -> Result<(), String> {
        let source = source_dataframe()?;
        let result_df = df![
            "validation_result" => [false],
            "count_result" => [1u32],
        ]
        .map_err(|error| format!("result dataframe should build: {error}"))?;

        let error = collect_result(source, result_df, vec![CATEGORY_COLUMN.to_string()])
            .err()
            .ok_or_else(|| "missing group column should fail closed".to_string())?;

        let message = error.to_string();
        assert!(
            message.contains("missing GROUP BY column 'category'"),
            "expected missing GROUP BY column error, got: {message}"
        );
        assert!(
            message.contains("Available columns"),
            "expected available-column context, got: {message}"
        );
        Ok(())
    }

    #[test]
    fn missing_source_group_column_for_affected_rows_fails_closed() -> Result<(), String> {
        let source = df![AMOUNT_COLUMN => [1i64, 2]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let result_df = df![
            CATEGORY_COLUMN => ["a"],
            "validation_result" => [false],
            "count_result" => [1u32],
        ]
        .map_err(|error| format!("result dataframe should build: {error}"))?;

        let error = collect_result(source, result_df, vec![CATEGORY_COLUMN.to_string()])
            .err()
            .ok_or_else(|| "missing source group column should fail closed".to_string())?;

        let message = error.to_string();
        assert!(
            message.contains("Failed to find affected rows"),
            "expected affected-row lookup error, got: {message}"
        );
        assert!(
            message.contains(CATEGORY_COLUMN),
            "expected missing column name in error, got: {message}"
        );
        Ok(())
    }

    #[test]
    fn missing_aggregate_expression_fails_before_parse() -> Result<(), String> {
        let source = source_dataframe()?;
        let mut validation = validation();
        validation.expression = None;

        let error = execute_aggregate_validation(AggregateValidationRequest {
            df: &source,
            validation: &validation,
            node: AggregateValidationNode {
                id: NODE_ID,
                name: NODE_NAME,
            },
        })
        .err()
        .ok_or_else(|| "missing aggregate expression should fail closed".to_string())?;

        let message = error.to_string();
        assert!(
            message.contains("enabled but missing an expression"),
            "expected missing-expression error, got: {message}"
        );
        assert!(
            message.contains("aggregate validation"),
            "expected validation name in error, got: {message}"
        );
        Ok(())
    }

    #[test]
    fn blank_aggregate_expression_fails_before_parse() -> Result<(), String> {
        let source = source_dataframe()?;
        let mut validation = validation();
        validation.expression = Some("  \t".to_string());

        let error = execute_aggregate_validation(AggregateValidationRequest {
            df: &source,
            validation: &validation,
            node: AggregateValidationNode {
                id: NODE_ID,
                name: NODE_NAME,
            },
        })
        .err()
        .ok_or_else(|| "blank aggregate expression should fail closed".to_string())?;

        let message = error.to_string();
        assert!(
            message.contains("enabled but has an empty expression"),
            "expected empty-expression error, got: {message}"
        );
        assert!(
            message.contains("aggregate validation"),
            "expected validation name in error, got: {message}"
        );
        Ok(())
    }

    #[test]
    fn out_of_bounds_group_index_fails_closed() -> Result<(), String> {
        let result_df = df![
            CATEGORY_COLUMN => ["a"],
            "validation_result" => [false],
            "count_result" => [1u32],
        ]
        .map_err(|error| format!("result dataframe should build: {error}"))?;

        let error = extract_group_values(&result_df, &[CATEGORY_COLUMN.to_string()], 1)
            .err()
            .ok_or_else(|| "out-of-bounds group index should fail closed".to_string())?;

        let message = error.to_string();
        assert!(
            message.contains("group index 1 exceeds result row count 1"),
            "expected group index bounds error, got: {message}"
        );
        Ok(())
    }

    /// Affected source rows of every failed group, in group order.
    fn affected_rows_per_group(
        source: &SharedDataFrame,
        expression: &str,
    ) -> Result<Vec<Vec<usize>>, String> {
        let validation = Validation::new("typed group", expression, "bad group");
        let errors = execute_aggregate_validation(AggregateValidationRequest {
            df: source,
            validation: &validation,
            node: AggregateValidationNode {
                id: NODE_ID,
                name: NODE_NAME,
            },
        })
        .map_err(|error| format!("{expression} should execute: {error}"))?;
        errors
            .into_iter()
            .map(|error| match error {
                ValidationErrorRecord::AggregateLevel { affected_rows, .. } => Ok(affected_rows),
                _ => Err("expected aggregate-level error".to_string()),
            })
            .collect()
    }

    #[test]
    fn integer_group_keys_report_their_affected_rows() -> Result<(), String> {
        let source = df![AMOUNT_COLUMN => [1i64, 1, 2, 2, 3]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;

        let groups = affected_rows_per_group(&source, "COUNT(amount) GROUP BY amount <= 1")?;

        assert_eq!(groups, vec![vec![0, 1], vec![2, 3]]);
        Ok(())
    }

    #[test]
    fn float_and_boolean_group_keys_report_their_affected_rows() -> Result<(), String> {
        let source = df![
            "score" => [1.5f64, 1.5, 2.0],
            "flag" => [true, false, true],
        ]
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("source dataframe should build: {error}"))?;

        // Each expression is the requirement, so the groups that violate it are reported.
        assert_eq!(
            affected_rows_per_group(&source, "COUNT(*) GROUP BY score <= 1")?,
            vec![vec![0, 1]]
        );
        assert_eq!(
            affected_rows_per_group(&source, "COUNT(*) GROUP BY flag <= 1")?,
            vec![vec![0, 2]]
        );
        Ok(())
    }

    #[test]
    fn missing_group_keys_report_the_rows_with_a_missing_key() -> Result<(), String> {
        let source = df!["key" => [Some(1i64), None, None, Some(2)]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;

        let groups = affected_rows_per_group(&source, "COUNT(*) GROUP BY key > 2")?;

        assert_eq!(groups, vec![vec![0], vec![1, 2], vec![3]]);
        Ok(())
    }

    /// Group key text, affected rows, and message of every failed group.
    fn failed_groups(
        source: &SharedDataFrame,
        expression: &str,
    ) -> Result<Vec<(String, Vec<usize>, String)>, String> {
        let validation = Validation::new("grouped", expression, "duplicated");
        let errors = execute_aggregate_validation(AggregateValidationRequest {
            df: source,
            validation: &validation,
            node: AggregateValidationNode {
                id: NODE_ID,
                name: NODE_NAME,
            },
        })
        .map_err(|error| format!("{expression} should execute: {error}"))?;
        errors
            .into_iter()
            .map(|error| match error {
                ValidationErrorRecord::AggregateLevel {
                    group_by_values,
                    affected_rows,
                    message,
                    ..
                } => {
                    let mut keys: Vec<String> = group_by_values
                        .iter()
                        .map(|(column, value)| format!("{column}={value}"))
                        .collect();
                    keys.sort();
                    Ok((keys.join(","), affected_rows, message))
                }
                _ => Err("expected aggregate-level error".to_string()),
            })
            .collect()
    }

    #[test]
    fn credential_group_keys_are_masked_but_still_find_their_rows() -> Result<(), String> {
        let source = df![
            "api_key" => ["key-SECRET", "key-SECRET", "other-SECRET"],
            CATEGORY_COLUMN => ["a", "a", "b"],
        ]
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("source dataframe should build: {error}"))?;

        // Each key may appear once, so the duplicated key and the duplicated
        // category are the violations.
        let keyed = failed_groups(&source, "COUNT(*) GROUP BY api_key <= 1")?;
        let categorized = failed_groups(&source, "COUNT(*) GROUP BY category <= 1")?;

        assert_eq!(
            keyed,
            [(
                "api_key=[REDACTED]".to_string(),
                vec![0, 1],
                "duplicated (api_key: [REDACTED])".to_string()
            )]
        );
        assert_eq!(
            categorized,
            [(
                "category=a".to_string(),
                vec![0, 1],
                "duplicated (category: a)".to_string()
            )]
        );
        Ok(())
    }
}
