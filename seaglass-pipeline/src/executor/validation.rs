//! Node validation logic for the pipeline executor.
//!
//! This module contains logic for applying validation rules to nodes
//! in the pipeline, including error and warning handling.

use super::aggregate_validation::{
    AggregateValidationNode, AggregateValidationRequest, contains_aggregate_expression,
    execute_aggregate_validation,
};
use crate::executor::ExecutorError;
use crate::schema::{Pipeline, ValidationConfig};
use crate::validation::{ValidationErrorRecord, ValidationReport};
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_sql::WhereClauseAdapter;
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::validation::ValidationMode;

#[derive(Debug, Clone, Copy)]
pub struct NodeValidationContext<'a> {
    pub node_id: &'a str,
    pub node_name: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationExecutionPolicy {
    pub enabled: bool,
    pub stop_on_error: bool,
    pub max_errors_count: usize,
    pub max_warnings_count: usize,
}

impl Default for ValidationExecutionPolicy {
    fn default() -> Self {
        let config = ValidationConfig::default();
        Self {
            enabled: config.enabled,
            stop_on_error: config.stop_on_error,
            max_errors_count: usize::try_from(config.max_errors_count).unwrap_or(usize::MAX),
            max_warnings_count: usize::try_from(config.max_warnings_count).unwrap_or(usize::MAX),
        }
    }
}

pub fn validation_execution_policy(
    config: &ValidationConfig,
) -> Result<ValidationExecutionPolicy, ExecutorError> {
    if is_legacy_zero_validation_config(config) {
        return Ok(ValidationExecutionPolicy::default());
    }
    let defaults = ValidationConfig::default();
    let max_errors_count = positive_validation_limit(
        "max_errors_count",
        config.max_errors_count,
        defaults.max_errors_count,
    )?;
    let max_warnings_count = positive_validation_limit(
        "max_warnings_count",
        config.max_warnings_count,
        defaults.max_warnings_count,
    )?;
    for (field, value) in [
        ("validate_types", config.validate_types),
        ("validate_ranges", config.validate_ranges),
        ("validate_formats", config.validate_formats),
        ("validate_business_rules", config.validate_business_rules),
        ("validate_references", config.validate_references),
    ] {
        if !value {
            return Err(unsupported_validation_policy(
                field,
                "category-specific validation toggles are not mapped to node rules",
            ));
        }
    }
    Ok(ValidationExecutionPolicy {
        enabled: config.enabled,
        stop_on_error: config.stop_on_error,
        max_errors_count,
        max_warnings_count,
    })
}

fn is_legacy_zero_validation_config(config: &ValidationConfig) -> bool {
    !config.enabled
        && !config.stop_on_error
        && config.max_errors_count == 0
        && config.max_warnings_count == 0
        && !config.validate_types
        && !config.validate_ranges
        && !config.validate_formats
        && !config.validate_business_rules
        && !config.validate_references
}

fn positive_validation_limit(
    field: &str,
    value: u32,
    compatibility_default: u32,
) -> Result<usize, ExecutorError> {
    let effective = if value == 0 {
        compatibility_default
    } else {
        value
    };
    usize::try_from(effective).map_err(|_| {
        unsupported_validation_policy(field, "validation collection limit exceeds usize")
    })
}

fn unsupported_validation_policy(field: &str, reason: &str) -> ExecutorError {
    ExecutorError::UnsupportedValidationPolicy {
        field: field.to_string(),
        reason: reason.to_string(),
    }
}

/// Apply node-level validation with compatibility policy defaults.
pub fn apply_node_validation(
    df: &SharedDataFrame,
    validations: &[Validation],
    context: NodeValidationContext<'_>,
) -> Result<(SharedDataFrame, ValidationReport), ExecutorError> {
    apply_node_validation_with_policy(
        df,
        validations,
        context,
        ValidationExecutionPolicy::default(),
    )
}

pub fn apply_node_validation_with_policy(
    df: &SharedDataFrame,
    validations: &[Validation],
    context: NodeValidationContext<'_>,
    policy: ValidationExecutionPolicy,
) -> Result<(SharedDataFrame, ValidationReport), ExecutorError> {
    debug_assert!(!context.node_id.is_empty(), "node id must not be empty");
    debug_assert!(
        !context.node_name.trim().is_empty(),
        "node name must not be empty"
    );

    let mut findings = ValidationReport::new();
    if validations.is_empty() || !policy.enabled {
        return Ok((df.clone(), findings));
    }

    for validation in validations {
        if !validation.enabled {
            continue;
        }
        let expression = require_validation_expression(validation)?;
        let errors_before = findings.errors.len();
        let warnings_before = findings.warnings.len();
        if let Err(error) =
            parse_and_execute_single_validation(df, validation, expression, context, &mut findings)
        {
            record_validation_execution_error(
                df,
                validation,
                expression,
                context,
                &error,
                &mut findings,
            );
        }
        let violation_added =
            findings.errors.len() > errors_before || findings.warnings.len() > warnings_before;
        let fail_marker = fail_mode_marker(&findings, errors_before, validation);
        apply_validation_collection_limits(&mut findings, policy, fail_marker, expression);
        if violation_added && validation_stops_after_violation(validation, policy) {
            break;
        }
    }

    Ok((df.clone(), findings))
}

fn fail_mode_marker(
    findings: &ValidationReport,
    errors_before: usize,
    validation: &Validation,
) -> Option<ValidationErrorRecord> {
    if !matches!(
        validation.mode,
        ValidationMode::Strict | ValidationMode::Fail
    ) {
        return None;
    }
    findings.errors.get(errors_before).cloned()
}

fn apply_validation_collection_limits(
    findings: &mut ValidationReport,
    policy: ValidationExecutionPolicy,
    fail_marker: Option<ValidationErrorRecord>,
    expression: &str,
) {
    findings.errors.truncate(policy.max_errors_count);
    findings.warnings.truncate(policy.max_warnings_count);
    let Some(fail_marker) = fail_marker else {
        return;
    };
    if findings
        .errors
        .iter()
        .any(|error| error.condition() == expression)
    {
        return;
    }
    if findings.errors.len() >= policy.max_errors_count {
        findings.errors.pop();
    }
    findings.errors.push(fail_marker);
}

fn validation_stops_after_violation(
    validation: &Validation,
    policy: ValidationExecutionPolicy,
) -> bool {
    policy.stop_on_error
        || matches!(
            validation.mode,
            ValidationMode::Strict | ValidationMode::Fail
        )
}

fn record_validation_execution_error(
    df: &SharedDataFrame,
    validation: &Validation,
    expression: &str,
    context: NodeValidationContext<'_>,
    error: &ExecutorError,
    findings: &mut ValidationReport,
) {
    let message = format!(
        "Validation execution error: {}. Available columns: {:?}",
        error,
        df.get_column_names()
    );
    if validation.mode == ValidationMode::Warn {
        findings
            .warnings
            .push(format!("Validation '{}': {message}", validation.name));
        return;
    }
    findings.errors.push(ValidationErrorRecord::new_row_level(
        crate::validation::error::RowLevelErrorParams {
            node_id: context.node_id.to_string(),
            node_name: context.node_name.to_string(),
            column: "validation_error".to_string(),
            row: None,
            original_row: None,
            value: Some(format!(
                "Validation '{}' failed to execute",
                validation.name
            )),
            condition: expression.to_string(),
            message,
            color: validation.color.clone(),
            tags: validation.tags.clone(),
        },
    ));
}

pub fn ensure_validation_outcome(pipeline: &Pipeline) -> Result<(), ExecutorError> {
    for node in &pipeline.pipeline {
        let Some(report) = node.validation_report.as_ref() else {
            continue;
        };
        if pipeline.validation.stop_on_error && !report.errors.is_empty() {
            return Err(ExecutorError::ValidationFailed(format!(
                "Node '{}' reported {} validation error(s) under pipeline stop-on-error policy",
                node.id,
                report.errors.len()
            )));
        }
        for validation in &node.validations {
            if !validation.enabled
                || !matches!(
                    validation.mode,
                    ValidationMode::Strict | ValidationMode::Fail
                )
            {
                continue;
            }
            let Some(expression) = validation.expression.as_deref() else {
                continue;
            };
            let violation_count = report
                .errors
                .iter()
                .filter(|error| error.condition() == expression)
                .count();
            if violation_count > 0 {
                return Err(ExecutorError::ValidationFailed(format!(
                    "Node '{}' validation '{}' reported {} fail-mode violation(s)",
                    node.id, validation.name, violation_count
                )));
            }
        }
    }
    Ok(())
}

fn require_validation_expression(validation: &Validation) -> Result<&str, ExecutorError> {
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

// =============================================================================
// Tiger Style: Extracted helper types and functions for validation processing
// =============================================================================
//
// Why: The original parse_and_execute_single_validation was ~270 lines with
// deeply nested control flow (4+ levels). Tiger Style mandates:
// - Functions <70 lines for readability and testability
// - Maximum 3 levels of nesting for cognitive simplicity
// - Single responsibility per function
//
// The refactoring extracts three focused helpers:
// 1. validate_expression() - parses expression and builds validation DataFrame
// 2. apply_validation() - applies validation logic to DataFrame rows
// =============================================================================

/// Tiger Style: Parse and evaluate a validation expression against a DataFrame.
///
/// Why: Separates expression parsing (which can fail) from result processing.
/// This allows the caller to handle parse errors distinctly from validation
/// failures, improving error messages and debuggability.
///
/// Returns the validation DataFrame with boolean results and original row indices.
/// Functional core: Parse and evaluate a validation expression into a DataFrame.
/// Pure computation — no logging or side effects.
fn validate_expression(df: &SharedDataFrame, expr: &str) -> Result<DataFrame, ExecutorError> {
    // Tiger Style: Early return for parse errors with context
    let adapter = WhereClauseAdapter::new();
    let condition_expr = adapter
        .parse_where_clause(expr)
        .map_err(|e| ExecutorError::ValidationFailed(format!("Condition parse error: {e}")))?;

    // Tiger Style: Why use a special column name?
    // The "_original_row_index" column preserves row positions from the input
    // DataFrame, which is critical for error reporting. Validation may filter
    // or reorder rows, so we need to track where each row came from.
    let indices_column = "_original_row_index";

    let validation_df = df
        .as_ref()
        .clone()
        .lazy()
        .with_row_index(indices_column, None)
        .with_column(condition_expr.alias("validation_result"))
        .collect_in_memory()
        .map_err(|e| ExecutorError::ValidationFailed(format!("{e}")))?;

    // Tiger Style: Assert invariant - validation should not change row count
    debug_assert_eq!(
        validation_df.height(),
        df.height(),
        "Validation should not alter row count"
    );

    Ok(validation_df)
}

/// Tiger Style: Context for processing a single failed validation row.
/// Why: Bundles the data needed to create a ValidationErrorRecord, avoiding
/// deeply nested parameter lists in format_validation_results.
struct FailedRowContext<'a> {
    row_index: usize,
    original_row: u32,
    column_name: &'a str,
    value: Option<String>,
}

struct ValidationExecutionContext<'a> {
    df: &'a SharedDataFrame,
    validation: &'a Validation,
    expression: &'a str,
    node_id: &'a str,
    node_name: &'a str,
}

struct ValidationRenderContext {
    column_name: String,
    display_color: String,
}

/// Tiger Style: Process validation results and populate the report.
///
/// Why: This is the core logic that was duplicated across all ValidationMode
/// branches. By extracting it, we eliminate 100+ lines of duplication and
/// make the mode-specific behavior explicit in a single match statement.
fn apply_validation(
    exec: &ValidationExecutionContext<'_>,
    columns: &ValidationColumns<'_>,
    findings: &mut ValidationReport,
) -> Result<(), ExecutorError> {
    debug_assert!(!exec.node_id.is_empty(), "node id must not be empty");
    debug_assert_eq!(
        columns.validation_bool.len(),
        columns.indices_u32.len(),
        "validation result columns must have matching lengths"
    );

    let render = build_validation_render_context(exec.validation, exec.expression);
    let failed_row_count = columns
        .validation_bool
        .iter()
        .filter(|valid| !matches!(valid, Some(true)))
        .count();

    if failed_row_count > 0 {
        findings.errors.reserve(failed_row_count);
    }

    for (row_index, (valid, original_row)) in columns
        .validation_bool
        .iter()
        .zip(columns.indices_u32.iter())
        .enumerate()
    {
        if matches!(valid, Some(true)) {
            continue;
        }

        let Some(original_row) = original_row else {
            return Err(ExecutorError::ValidationFailed(format!(
                "Validation '{}' did not produce an original row index for result row {}",
                exec.validation.name, row_index
            )));
        };

        let ctx = FailedRowContext {
            row_index,
            original_row,
            column_name: &render.column_name,
            value: lookup_failed_value(exec.df, &render.column_name, row_index),
        };

        process_failed_row(&ctx, exec, &render, findings);
    }

    Ok(())
}

fn build_validation_render_context(
    validation: &Validation,
    expression: &str,
) -> ValidationRenderContext {
    let column_name = WhereClauseAdapter::new()
        .extract_columns(expression)
        .ok()
        .and_then(|cols| cols.into_iter().next())
        .unwrap_or_else(|| "unknown".to_string());

    ValidationRenderContext {
        column_name,
        display_color: validation.get_display_color(),
    }
}

fn lookup_failed_value(
    df: &SharedDataFrame,
    column_name: &str,
    row_index: usize,
) -> Option<String> {
    df.column(column_name)
        .ok()
        .map(|column| format!("{:?}", column.get(row_index).unwrap_or(AnyValue::Null)))
}

/// Tiger Style: Handle a single failed validation row based on validation mode.
/// Functional core: Pure result builder — no side effects.
fn process_failed_row(
    ctx: &FailedRowContext<'_>,
    exec: &ValidationExecutionContext<'_>,
    render: &ValidationRenderContext,
    findings: &mut ValidationReport,
) {
    debug_assert!(!ctx.column_name.is_empty(), "column name must not be empty");
    debug_assert!(!exec.node_id.is_empty(), "node id must not be empty");

    if exec.validation.mode == ValidationMode::Warn {
        findings.warnings.push(format!(
            "Validation '{}' failed at row {} (column: {}): {}",
            exec.validation.name, ctx.original_row, ctx.column_name, exec.validation.error_message
        ));
        return;
    }

    let original_row = usize::try_from(ctx.original_row).ok();
    findings.errors.push(ValidationErrorRecord::new_row_level(
        crate::validation::error::RowLevelErrorParams {
            node_id: exec.node_id.to_string(),
            node_name: exec.node_name.to_string(),
            column: render.column_name.clone(),
            row: Some(ctx.row_index),
            original_row,
            value: ctx.value.clone(),
            condition: exec.expression.to_string(),
            message: exec.validation.error_message.clone(),
            color: Some(render.display_color.clone()),
            tags: exec.validation.tags.clone(),
        },
    ));
}

/// Tiger Style: Extract validation result columns from the validation DataFrame.
///
/// Why: Separates the error-prone column extraction from the main orchestrator,
/// making error handling explicit and reducing nesting in the main function.
struct ValidationColumns<'a> {
    validation_bool: &'a BooleanChunked,
    indices_u32: &'a UInt32Chunked,
}

/// Tiger Style: Extract and validate the result columns from validation DataFrame.
fn extract_validation_columns(
    validation_df: &DataFrame,
    input_row_count: usize,
) -> Result<(BooleanChunked, UInt32Chunked), ExecutorError> {
    let validation_results = validation_df.column("validation_result").map_err(|e| {
        ExecutorError::ValidationFailed(format!("Failed to get validation results: {e}"))
    })?;

    let original_indices = validation_df.column("_original_row_index").map_err(|e| {
        ExecutorError::ValidationFailed(format!("Failed to get original indices: {e}"))
    })?;

    let validation_bool = validation_results.bool().map_err(|e| {
        ExecutorError::ValidationFailed(format!("Validation results are not boolean: {e}"))
    })?;

    let indices_u32 = original_indices.u32().map_err(|e| {
        ExecutorError::ValidationFailed(format!("Original indices are not u32: {e}"))
    })?;

    // Tiger Style: Assert invariant - results should match input size
    debug_assert_eq!(
        validation_bool.len(),
        input_row_count,
        "Validation results count should match input row count"
    );

    Ok((validation_bool.clone(), indices_u32.clone()))
}

/// Tiger Style: Process validation results based on mode.
///
/// Why: Consolidates the duplicated apply_validation calls and mode-specific
/// logging into a single function, reducing the main orchestrator's complexity.
fn process_validation_by_mode(
    exec: &ValidationExecutionContext<'_>,
    columns: &ValidationColumns<'_>,
    findings: &mut ValidationReport,
) -> Result<(), ExecutorError> {
    match exec.validation.mode {
        ValidationMode::Skip => Ok(()),
        ValidationMode::Strict
        | ValidationMode::Fail
        | ValidationMode::Warn
        | ValidationMode::Collect => apply_validation(exec, columns, findings),
    }
}

/// Helper function to parse and execute a single validation.
///
/// Tiger Style: Thin orchestrator (<70 lines) that coordinates:
/// 1. Aggregate validation handling (delegated to specialized module)
/// 2. Expression parsing via validate_expression()
/// 3. Column extraction via extract_validation_columns()
/// 4. Mode-based processing via process_validation_by_mode()
fn parse_and_execute_single_validation(
    df: &SharedDataFrame,
    validation: &Validation,
    expr: &str,
    context: NodeValidationContext<'_>,
    findings: &mut ValidationReport,
) -> Result<(), ExecutorError> {
    debug_assert!(!context.node_id.is_empty(), "node id must not be empty");
    debug_assert!(
        !context.node_name.trim().is_empty(),
        "node name must not be empty"
    );

    // Handle aggregate validations separately
    if contains_aggregate_expression(expr) {
        let errors = execute_aggregate_validation(AggregateValidationRequest {
            df,
            validation,
            node: AggregateValidationNode {
                id: context.node_id,
                name: context.node_name,
            },
        })?;
        if validation.mode == ValidationMode::Warn {
            findings.warnings.extend(
                errors
                    .into_iter()
                    .map(|error| format!("Validation '{}': {}", validation.name, error.message())),
            );
        } else {
            findings.errors.extend(errors);
        }
        return Ok(());
    }

    // Step 1: Parse and evaluate expression
    let validation_df = validate_expression(df, expr)?;

    // Step 2: Extract result columns
    let (validation_bool, indices_u32) = extract_validation_columns(&validation_df, df.height())?;

    // Step 3: Process results based on validation mode
    let columns = ValidationColumns {
        validation_bool: &validation_bool,
        indices_u32: &indices_u32,
    };
    let exec = ValidationExecutionContext {
        df,
        validation,
        expression: expr,
        node_id: context.node_id,
        node_name: context.node_name,
    };
    process_validation_by_mode(&exec, &columns, findings)?;

    Ok(())
}

/// Apply validation to multiple dataframes
pub fn apply_validations(
    dataframes: &[SharedDataFrame],
    validations: &[Validation],
) -> Result<Vec<ValidationReport>, ExecutorError> {
    let mut findings_by_dataframe = Vec::with_capacity(dataframes.len());

    for (dataframe_index, df) in dataframes.iter().enumerate() {
        let node_id = format!("df_{dataframe_index}");
        let node_name = format!("DataFrame {dataframe_index}");
        let (_, findings) = apply_node_validation(
            df,
            validations,
            NodeValidationContext {
                node_id: &node_id,
                node_name: &node_name,
            },
        )?;
        findings_by_dataframe.push(findings);
    }

    Ok(findings_by_dataframe)
}

/// Get summary of validation issues
pub fn get_validation_summary(findings: &ValidationReport) -> String {
    if findings.errors.is_empty() && findings.warnings.is_empty() {
        "Validation passed".to_string()
    } else {
        format!(
            "Validation found {} errors and {} warnings",
            findings.errors.len(),
            findings.warnings.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

    const NODE_ID: &str = "validation_node";
    const NODE_NAME: &str = "Validation Node";
    const EXPECTED_NULL_FAILURE_COUNT: usize = 2;
    const TIGHT_ERROR_LIMIT: u32 = 1;

    fn validation(expression: &str) -> Validation {
        Validation::new("age check", expression, "age must be greater than 50")
            .with_mode(ValidationMode::Fail)
    }

    fn context() -> NodeValidationContext<'static> {
        NodeValidationContext {
            node_id: NODE_ID,
            node_name: NODE_NAME,
        }
    }

    #[test]
    fn null_validation_results_are_recorded_as_failures() -> Result<(), String> {
        let source = df!["age" => &[Some(60i64), None, Some(40i64)]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let validations = [validation("age > 50")];

        let (_, report) = apply_node_validation(&source, &validations, context())
            .map_err(|error| format!("validation should execute: {error}"))?;

        assert_eq!(report.errors.len(), EXPECTED_NULL_FAILURE_COUNT);
        assert_eq!(report.errors[0].row(), Some(1_u64));
        assert_eq!(report.errors[1].row(), Some(2_u64));
        Ok(())
    }

    #[test]
    fn warn_mode_records_advisory_findings_without_errors() -> Result<(), String> {
        let source = df!["age" => &[40_i64, 60_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let validations =
            [Validation::new("warn", "age > 50", "age warning").with_mode(ValidationMode::Warn)];

        let (_, report) = apply_node_validation(&source, &validations, context())
            .map_err(|error| format!("warning validation should execute: {error}"))?;

        assert!(report.errors.is_empty());
        assert_eq!(report.warnings.len(), 1);
        Ok(())
    }

    #[test]
    fn stop_on_error_skips_later_validation_steps() -> Result<(), String> {
        let source = df!["age" => &[40_i64, 60_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let validations = [
            Validation::new("first", "age > 50", "first failure")
                .with_mode(ValidationMode::Collect),
            Validation::new("second", "age < 0", "second failure")
                .with_mode(ValidationMode::Collect),
        ];
        let policy = ValidationExecutionPolicy {
            enabled: true,
            stop_on_error: true,
            ..ValidationExecutionPolicy::default()
        };

        let (_, report) =
            apply_node_validation_with_policy(&source, &validations, context(), policy)
                .map_err(|error| format!("stop-on-error validation should execute: {error}"))?;

        assert_eq!(report.errors.len(), 1);
        assert!(
            report
                .errors
                .iter()
                .all(|error| error.condition() == "age > 50"),
            "later validation conditions must not appear after stop-on-error"
        );
        Ok(())
    }

    #[test]
    fn disabled_validation_section_skips_node_rules() -> Result<(), String> {
        let source = df!["age" => &[40_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let policy = ValidationExecutionPolicy {
            enabled: false,
            stop_on_error: true,
            ..ValidationExecutionPolicy::default()
        };

        let (_, report) = apply_node_validation_with_policy(
            &source,
            &[validation("age > 50")],
            context(),
            policy,
        )
        .map_err(|error| format!("disabled validation should return cleanly: {error}"))?;

        assert!(report.errors.is_empty());
        assert!(report.warnings.is_empty());
        Ok(())
    }

    #[test]
    fn legacy_zero_validation_struct_uses_runtime_defaults() {
        let config = ValidationConfig {
            enabled: false,
            stop_on_error: false,
            max_errors_count: 0,
            max_warnings_count: 0,
            validate_types: false,
            validate_ranges: false,
            validate_formats: false,
            validate_business_rules: false,
            validate_references: false,
        };

        let policy = validation_execution_policy(&config)
            .expect("legacy zeroed validation struct should normalize to defaults");

        assert_eq!(policy, ValidationExecutionPolicy::default());
    }

    #[test]
    fn legacy_zero_collection_limits_use_runtime_defaults() {
        let config = ValidationConfig {
            max_errors_count: 0,
            max_warnings_count: 0,
            ..ValidationConfig::default()
        };

        let policy = validation_execution_policy(&config)
            .expect("legacy zero limits should normalize to defaults");
        let defaults = ValidationExecutionPolicy::default();

        assert_eq!(policy.max_errors_count, defaults.max_errors_count);
        assert_eq!(policy.max_warnings_count, defaults.max_warnings_count);
    }

    #[test]
    fn custom_positive_collection_limit_is_honored() -> Result<(), String> {
        let source = df!["age" => &[40_i64, 60_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let config = ValidationConfig {
            max_errors_count: TIGHT_ERROR_LIMIT,
            ..ValidationConfig::default()
        };
        let policy = validation_execution_policy(&config)
            .map_err(|error| format!("positive custom limit should be admitted: {error}"))?;
        let validation = Validation::new("collect", "age > 100", "collect failure")
            .with_mode(ValidationMode::Collect);

        let (_, report) = apply_node_validation_with_policy(
            &source,
            std::slice::from_ref(&validation),
            context(),
            policy,
        )
        .map_err(|error| format!("bounded validation should execute: {error}"))?;

        assert_eq!(
            report.errors.len(),
            usize::try_from(TIGHT_ERROR_LIMIT).unwrap_or(usize::MAX)
        );
        Ok(())
    }

    #[test]
    fn unsupported_validation_section_field_fails_closed() {
        let config = ValidationConfig {
            validate_ranges: false,
            ..ValidationConfig::default()
        };

        let error = validation_execution_policy(&config)
            .expect_err("unmapped validation category control must fail preflight");

        assert!(matches!(
            error,
            ExecutorError::UnsupportedValidationPolicy { ref field, .. }
                if field == "validate_ranges"
        ));
    }

    #[test]
    fn fail_mode_report_controls_pipeline_outcome() -> Result<(), String> {
        let source = df!["age" => &[40_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let validation = validation("age > 50");
        let (_, report) =
            apply_node_validation(&source, std::slice::from_ref(&validation), context())
                .map_err(|error| format!("fail validation should execute: {error}"))?;
        let mut node = crate::schema::Node::new(NODE_ID, NODE_NAME);
        node.validations.push(validation);
        node.validation_report = Some(report);
        let pipeline = Pipeline::with_nodes(vec![node]);

        let error = ensure_validation_outcome(&pipeline)
            .expect_err("fail-mode report must reject successful finalization");

        assert!(
            matches!(error, ExecutorError::ValidationFailed(ref reason) if reason.contains("fail-mode violation"))
        );
        Ok(())
    }
}
