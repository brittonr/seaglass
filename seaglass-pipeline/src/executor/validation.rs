//! Node validation logic for the pipeline executor.
//!
//! This module contains logic for applying validation rules to nodes
//! in the pipeline, including error and warning handling.

use super::aggregate_validation::{
    contains_aggregate_expression, execute_aggregate_validation, AggregateValidationNode,
    AggregateValidationRequest,
};
use crate::executor::ExecutorError;
use crate::schema::{Pipeline, ValidationConfig};
use crate::validation::report::ValidationReportIssueCounts;
use crate::validation::{ValidationErrorRecord, ValidationReport};
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_sql::WhereClauseAdapter;
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::pipeline::validation_report::format_failed_row_warning;
use seaglass_types::pipeline::validation_report::parse_failed_row_warning;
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
    /// Collect every failing row for the rejected-rows sink.
    pub collect_rejects: bool,
    /// Remove failing rows from each validated node's output.
    pub split_on_failure: bool,
}

impl Default for ValidationExecutionPolicy {
    fn default() -> Self {
        let config = ValidationConfig::default();
        Self {
            enabled: config.enabled,
            stop_on_error: config.stop_on_error,
            max_errors_count: usize::try_from(config.max_errors_count).unwrap_or(usize::MAX),
            max_warnings_count: usize::try_from(config.max_warnings_count).unwrap_or(usize::MAX),
            collect_rejects: false,
            split_on_failure: false,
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
    if let Some(field) = config.unsupported_category_toggle() {
        return Err(unsupported_validation_policy(
            field,
            "category-specific validation toggles are not mapped to node rules",
        ));
    }
    Ok(ValidationExecutionPolicy {
        enabled: config.enabled,
        stop_on_error: config.stop_on_error,
        max_errors_count,
        max_warnings_count,
        collect_rejects: config.rejected_output.is_some(),
        split_on_failure: config.on_failure
            == seaglass_types::pipeline::config::ValidationFailureMode::Split,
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
    let mut masks = Vec::new();
    apply_node_validation_with_policy_and_masks(df, validations, context, policy, &mut masks)
}

/// Apply validation and keep each enabled rule's row mask for the rejected-rows sink.
pub fn apply_node_validation_with_policy_and_masks(
    df: &SharedDataFrame,
    validations: &[Validation],
    context: NodeValidationContext<'_>,
    policy: ValidationExecutionPolicy,
    masks: &mut Vec<(String, BooleanChunked)>,
) -> Result<(SharedDataFrame, ValidationReport), ExecutorError> {
    debug_assert_ne!(context.node_id.len(), 0, "node id must not be empty");
    debug_assert_ne!(
        context.node_name.trim().len(),
        0,
        "node name must not be empty"
    );

    let mut findings = ValidationReport::new();
    if validations.is_empty() || !policy.enabled {
        return Ok((df.clone(), findings));
    }

    let adapter = WhereClauseAdapter::new();
    let fused_results = evaluate_fused_row_rules(df, validations, &adapter);
    // Every finding, including those past the collection limits, so the report can count
    // what it does not record.
    let mut totals = ValidationReportIssueCounts {
        errors: 0,
        warnings: 0,
    };
    let mut error_conditions = std::collections::BTreeMap::<String, usize>::new();
    // `order` is the documented ordering index ("Index for explicit ordering of validations"); a
    // stable sort keeps list order for the default ties.
    let mut evaluation_order: Vec<usize> = (0..validations.len()).collect();
    evaluation_order.sort_by_key(|index| validations[*index].index);
    for index in evaluation_order {
        let validation = &validations[index];
        if !is_evaluated(validation) {
            continue;
        }
        let expression = require_validation_expression(validation)?;
        if policy.collect_rejects && contains_aggregate_expression(expression) {
            // An aggregate rule has no row identity, so it cannot contribute rejects.
            tracing::warn!(
                "[WARN] node '{}' validation '{}' uses an aggregate expression; it has no row-level rejects for the rejected-rows output",
                context.node_id,
                validation.name
            );
        }
        let errors_before = findings.errors.len();
        let warnings_before = findings.warnings.len();
        let exec = ValidationExecutionContext {
            df,
            validation,
            expression,
            node: context,
            adapter: &adapter,
            fused_result: fused_results.get(index).and_then(Option::as_ref),
            budget: RecordBudget::remaining(policy, &findings, validation),
        };
        let found = match parse_and_execute_single_validation(&exec, &mut findings, masks) {
            Ok(found) => found,
            Err(error) => {
                record_validation_execution_error(
                    df,
                    validation,
                    expression,
                    context,
                    &error,
                    &mut findings,
                );
                1
            }
        };
        if validation.mode == ValidationMode::Warn {
            totals.warnings = totals.warnings.saturating_add(found);
        } else if found > 0 {
            totals.errors = totals.errors.saturating_add(found);
            let count = error_conditions.entry(expression.to_string()).or_insert(0);
            *count = count.saturating_add(found);
        }
        let violation_added = found > 0
            || findings.errors.len() > errors_before
            || findings.warnings.len() > warnings_before;
        let fail_marker = fail_mode_marker(&findings, errors_before, validation);
        apply_validation_collection_limits(&mut findings, policy, fail_marker, expression);
        if violation_added && validation_stops_after_violation(validation, policy) {
            break;
        }
    }

    if totals.errors > findings.errors.len() || totals.warnings > findings.warnings.len() {
        findings.record_issue_totals(totals, error_conditions);
    }
    findings.set_rows_checked(df.height());
    Ok((df.clone(), findings))
}

/// Reserved rejected-row columns; a validated frame may not already carry them.
const REJECTED_NODE_COLUMN: &str = "_seaglass_node";
const REJECTED_RULES_COLUMN: &str = "_seaglass_rules";
const REJECTED_ROW_COLUMN: &str = "_seaglass_row";

/// Union of every rule's row mask: `true` where the row failed at least one rule.
pub(crate) fn rejected_mask(
    masks: &[(String, BooleanChunked)],
    height: usize,
) -> Result<Option<BooleanChunked>, ExecutorError> {
    if masks.is_empty() {
        return Ok(None);
    }
    let mut rejected = vec![false; height];
    for (_, mask) in masks {
        for (row, valid) in mask.iter().take(height).enumerate() {
            if !matches!(valid, Some(true)) {
                rejected[row] = true;
            }
        }
    }
    if !rejected.iter().any(|value| *value) {
        return Ok(None);
    }
    let series = Series::new("_seaglass_rejected".into(), &rejected);
    let mask = series
        .bool()
        .map_err(|error| {
            ExecutorError::ValidationFailed(format!("failed to build rejected-row mask: {error}"))
        })?
        .clone();
    Ok(Some(mask))
}

/// Build the rejected-rows frame for one node, or `None` when no row failed.
///
/// The frame keeps the node's original columns and adds the node id, every failed rule
/// name for the row, and the report's row number. Rules that cannot produce a row-level
/// failure (aggregate rules) never appear here; they are named by a warning instead.
pub(crate) fn rejected_rows_frame(
    df: &SharedDataFrame,
    node_id: &str,
    masks: &[(String, BooleanChunked)],
) -> Result<Option<DataFrame>, ExecutorError> {
    debug_assert_ne!(node_id.len(), 0, "rejected rows need the node id");
    if masks.is_empty() {
        return Ok(None);
    }
    let height = df.height();
    for reserved in [
        REJECTED_NODE_COLUMN,
        REJECTED_RULES_COLUMN,
        REJECTED_ROW_COLUMN,
    ] {
        if df.get_column_index(reserved).is_some() {
            return Err(ExecutorError::ValidationFailed(format!(
                "node '{node_id}' already has a column named '{reserved}', which the rejected-rows output reserves; rename it"
            )));
        }
    }
    let mut failed_rules: Vec<Vec<&str>> = vec![Vec::new(); height];
    for (rule, mask) in masks {
        for (row, valid) in mask.iter().take(height).enumerate() {
            if !matches!(valid, Some(true)) {
                failed_rules[row].push(rule.as_str());
            }
        }
    }
    let Some(mask) = rejected_mask(masks, height)? else {
        return Ok(None);
    };
    let mut frame = df.as_ref().filter(&mask).map_err(|error| {
        ExecutorError::ValidationFailed(format!("failed to gather rejected rows: {error}"))
    })?;
    let rows: Vec<u64> = (0_u64..u64::try_from(height).unwrap_or(u64::MAX))
        .filter(|row| {
            usize::try_from(*row)
                .ok()
                .and_then(|index| failed_rules.get(index))
                .is_some_and(|rules| !rules.is_empty())
        })
        .collect();
    let rule_text: Vec<String> = rows
        .iter()
        .map(|row| {
            usize::try_from(*row)
                .ok()
                .and_then(|index| failed_rules.get(index))
                .map(|rules| rules.join(";"))
                .unwrap_or_default()
        })
        .collect();
    let count = frame.height();
    debug_assert_eq!(count, rows.len());
    let node_names: Vec<String> = std::iter::repeat_n(node_id.to_string(), count).collect();
    for column in [
        Column::new(REJECTED_NODE_COLUMN.into(), node_names),
        Column::new(REJECTED_RULES_COLUMN.into(), rule_text),
        Column::new(REJECTED_ROW_COLUMN.into(), rows),
    ] {
        frame.with_column(column).map_err(|error| {
            ExecutorError::ValidationFailed(format!("failed to add rejected-row columns: {error}"))
        })?;
    }
    Ok(Some(frame))
}

/// Pure: a [`seaglass_types::pipeline::validation::report::format_failed_row_warning`] with
/// its row shifted by `offset`; any other text is returned unchanged.
fn shift_row_warning(warning: &str, offset: usize) -> String {
    let Some(parsed) = parse_failed_row_warning(warning) else {
        return warning.to_string();
    };
    format_failed_row_warning(
        parsed.rule_name,
        parsed.row.saturating_add(offset),
        parsed.column,
        parsed.message,
    )
}

/// Shift a report computed on a streaming chunk so its rows count from the start of the
/// node's whole input, as an in-memory run counts them; `offset` is the number of rows
/// the node validated in earlier chunks.
pub(crate) fn offset_report_rows(report: &mut ValidationReport, offset: usize) {
    if offset == 0 {
        return;
    }
    report.offset_rows(offset);
    for warning in &mut report.warnings {
        *warning = shift_row_warning(warning, offset);
    }
}

/// Detail records a row-level rule may still add before collection limits
/// truncate them. Building only these keeps the truncated report identical
/// while skipping records that would be discarded.
#[derive(Debug, Clone, Copy)]
struct RecordBudget {
    errors: usize,
    warnings: usize,
}

impl RecordBudget {
    fn remaining(
        policy: ValidationExecutionPolicy,
        findings: &ValidationReport,
        validation: &Validation,
    ) -> Self {
        let mut errors = policy
            .max_errors_count
            .saturating_sub(findings.errors.len());
        // Fail-mode rules always keep their first failure: the collection limit
        // re-inserts it as the fail marker even when the error budget is spent.
        if matches!(
            validation.mode,
            ValidationMode::Strict | ValidationMode::Fail
        ) {
            errors = errors.max(1);
        }
        Self {
            errors,
            warnings: policy
                .max_warnings_count
                .saturating_sub(findings.warnings.len()),
        }
    }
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

/// Whether a rule runs at all: a disabled rule and one in `skip` mode are not evaluated, so a
/// skipped rule that names a missing column cannot add an execution error to the report.
fn is_evaluated(validation: &Validation) -> bool {
    validation.enabled && validation.mode != ValidationMode::Skip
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
    // A missing-column error from the engine already lists the columns; appending our own list
    // duplicated it (and named the internal row-index column). Other execution errors get the
    // data's columns, without that internal column.
    // Polars lists every frame column in `valid columns: [...]`, including the executor's
    // internal row-index column; a user-facing diagnostic should name only data columns.
    let engine_message = error
        .to_string()
        .replace(&format!("\"{FALLBACK_ROW_INDEX_COLUMN}\", "), "")
        .replace(&format!("\"{FALLBACK_ROW_INDEX_COLUMN}\""), "");
    let message = if engine_message.contains("valid columns:") {
        format!("Validation execution error: {engine_message}")
    } else {
        let available: Vec<&str> = df
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .filter(|name| *name != FALLBACK_ROW_INDEX_COLUMN)
            .collect();
        format!("Validation execution error: {engine_message}. Available columns: {available:?}")
    };
    // A rule that cannot run (a missing column, a type error) checks nothing, and the report
    // counts it beside real violations, so say plainly that it was not evaluated.
    tracing::warn!(
        "Validation '{}' did not run, so it checked no rows: {message}",
        validation.name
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
        let counts = report.issue_counts();
        if pipeline.validation.stop_on_error && counts.errors > 0 {
            return Err(ExecutorError::ValidationFailed(format!(
                "Node '{}' reported {} validation error(s) under pipeline stop-on-error policy",
                node.id, counts.errors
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
            let violation_count = report.error_count_for_condition(expression);
            if violation_count > 0 {
                let detail = fail_mode_violation_detail(report, expression);
                return Err(ExecutorError::ValidationFailed(format!(
                    "Node '{}' validation '{}' reported {} fail-mode violation(s){detail}",
                    node.id, validation.name, violation_count
                )));
            }
        }
    }
    Ok(())
}

/// Longest reported cell value in a fail-mode diagnostic.
const MAX_FAILURE_VALUE_CHARS: usize = 80;

/// Sampled violations named in one fail-mode error line.
const MAX_FAILURE_VIOLATIONS: usize = 3;

/// Functional core: describe the sampled violations so a fail-mode error names
/// the offending rows, not only how many rows failed.
fn fail_mode_violation_detail(report: &ValidationReport, expression: &str) -> String {
    let violations: Vec<&ValidationErrorRecord> = report
        .errors
        .iter()
        .filter(|error| error.condition() == expression)
        .take(MAX_FAILURE_VIOLATIONS)
        .collect();
    match violations.as_slice() {
        [] => String::new(),
        [only] => first_violation_detail(only),
        many => {
            let rows = many
                .iter()
                .map(|error| violation_location(error))
                .collect::<Vec<String>>()
                .join("; ");
            format!("; first violations: {rows}")
        }
    }
}

/// Functional core: locate one sampled violation for a fail-mode diagnostic.
fn violation_location(error: &ValidationErrorRecord) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(column) = error.column() {
        parts.push(format!("column '{column}'"));
    }
    if let Some(row) = error.row() {
        parts.push(format!("row {row}"));
    }
    if let Some(value) = reported_value(error) {
        parts.push(format!("value '{value}'"));
    }
    parts.join(", ")
}

/// Functional core: the cell value to print, masked for sensitive columns.
fn reported_value(error: &ValidationErrorRecord) -> Option<String> {
    let value = error.value()?;
    if error
        .column()
        .is_some_and(seaglass_kernel::redaction::is_sensitive_column_name)
    {
        return Some(seaglass_kernel::redaction::REDACTED_VALUE.to_string());
    }
    Some(bounded_value(value))
}

/// Functional core: describe the first sampled violation so a fail-mode error
/// names the offending row, not only how many rows failed.
fn first_violation_detail(error: &ValidationErrorRecord) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(column) = error.column() {
        parts.push(format!("column '{column}'"));
    }
    if let Some(row) = error.row() {
        parts.push(format!("row {row}"));
    }
    if let Some(value) = reported_value(error) {
        parts.push(format!("value '{value}'"));
    }
    if parts.is_empty() {
        return format!("; first violation: {}", error.message());
    }
    format!(
        "; first violation: {} ({})",
        error.message(),
        parts.join(", ")
    )
}

/// Functional core: keep an offending cell value from flooding the error line.
fn bounded_value(value: &str) -> String {
    let mut bounded: String = value.chars().take(MAX_FAILURE_VALUE_CHARS).collect();
    if value.chars().count() > MAX_FAILURE_VALUE_CHARS {
        bounded.push('…');
    }
    bounded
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
// Extracted helper types and functions for validation processing
// =============================================================================
//
// Row-level rules of a node are evaluated together in one fused Polars query
// (evaluate_fused_row_rules). Any rule the fused query cannot answer falls back
// to per-rule evaluation (evaluate_single_rule), which keeps the historical
// query shape so recorded execution errors stay byte-identical.
// =============================================================================

/// Prefix for per-rule result columns in the fused node validation query.
const FUSED_RESULT_COLUMN_PREFIX: &str = "__seaglass_validation_result_";
/// Row index column of the per-rule fallback query. Kept because Polars error
/// text can echo the plan schema; a frame that already owns this column must
/// keep failing exactly as before, so the fused path skips such frames.
const FALLBACK_ROW_INDEX_COLUMN: &str = "_original_row_index";
/// Result column of the per-rule fallback query.
const FALLBACK_RESULT_COLUMN: &str = "validation_result";

/// Evaluate every eligible row-level rule of a node in one Polars query.
///
/// Returns one slot per validation, or an empty vector when nothing was fused.
/// `None` (or a missing slot) means the rule is evaluated individually:
/// disabled/aggregate rules, parse failures, non-boolean results, and every
/// rule when the fused query fails, so error attribution matches per-rule
/// execution exactly.
fn evaluate_fused_row_rules(
    df: &SharedDataFrame,
    validations: &[Validation],
    adapter: &WhereClauseAdapter,
) -> Vec<Option<BooleanChunked>> {
    if df.get_column_index(FALLBACK_ROW_INDEX_COLUMN).is_some() {
        return Vec::new();
    }
    let mut exprs = Vec::new();
    let slots: Vec<Option<usize>> = validations
        .iter()
        .map(|validation| {
            fused_rule_condition(validation, adapter).map(|condition| {
                let slot = exprs.len();
                exprs.push(condition.alias(fused_result_column(slot)));
                slot
            })
        })
        .collect();
    if exprs.is_empty() {
        return Vec::new();
    }
    // A fused failure is not reported here: every rule then re-runs alone and
    // records its own error exactly as per-rule execution would.
    let Ok(fused) = df
        .as_ref()
        .clone()
        .lazy()
        .with_columns(exprs)
        .collect_in_memory()
    else {
        return Vec::new();
    };
    debug_assert_eq!(
        fused.height(),
        df.height(),
        "Validation should not alter row count"
    );
    slots
        .into_iter()
        .map(|slot| slot.and_then(|slot| fused_boolean_result(&fused, slot)))
        .collect()
}

fn fused_rule_condition(validation: &Validation, adapter: &WhereClauseAdapter) -> Option<Expr> {
    if !is_evaluated(validation) {
        return None;
    }
    let expression = validation.expression.as_deref()?;
    if expression.trim().is_empty() || contains_aggregate_expression(expression) {
        return None;
    }
    rule_condition(adapter, validation, expression).ok()
}

/// The rule's `where_clause`, when it sets a non-empty one.
/// A row-level rule's condition, limited to the rows its `where_clause` selects: a row
/// the clause does not select (false or NULL) passes without evaluating the rule.
fn rule_condition(
    adapter: &WhereClauseAdapter,
    validation: &Validation,
    expression: &str,
) -> Result<Expr, ExecutorError> {
    let condition = adapter
        .parse_where_clause(expression)
        .map_err(|e| ExecutorError::ValidationFailed(format!("Condition parse error: {e}")))?;
    let Some(scope) = validation.scope() else {
        return Ok(condition);
    };
    let scope = adapter
        .parse_where_clause(scope)
        .map_err(|e| ExecutorError::ValidationFailed(format!("where_clause parse error: {e}")))?;
    Ok(seaglass_sql::scoped_condition(condition, scope))
}

fn fused_result_column(slot: usize) -> String {
    format!("{FUSED_RESULT_COLUMN_PREFIX}{slot}")
}

/// Non-boolean results fall back to per-rule evaluation so the dtype error
/// names the historical result column.
fn fused_boolean_result(fused: &DataFrame, slot: usize) -> Option<BooleanChunked> {
    let column = fused.column(&fused_result_column(slot)).ok()?;
    column.bool().ok().cloned()
}

/// Functional core: Parse and evaluate one validation expression on its own.
/// Pure computation — no logging or side effects.
fn evaluate_single_rule(
    df: &SharedDataFrame,
    adapter: &WhereClauseAdapter,
    validation: &Validation,
    expr: &str,
) -> Result<BooleanChunked, ExecutorError> {
    let condition_expr = rule_condition(adapter, validation, expr)?;

    let validation_df = df
        .as_ref()
        .clone()
        .lazy()
        .with_row_index(FALLBACK_ROW_INDEX_COLUMN, None)
        .with_column(condition_expr.alias(FALLBACK_RESULT_COLUMN))
        .collect_in_memory()
        .map_err(|e| ExecutorError::ValidationFailed(format!("{e}")))?;

    debug_assert_eq!(
        validation_df.height(),
        df.height(),
        "Validation should not alter row count"
    );

    let validation_results = validation_df.column(FALLBACK_RESULT_COLUMN).map_err(|e| {
        ExecutorError::ValidationFailed(format!("Failed to get validation results: {e}"))
    })?;
    let validation_bool = validation_results.bool().map_err(|e| {
        ExecutorError::ValidationFailed(format!("Validation results are not boolean: {e}"))
    })?;
    Ok(validation_bool.clone())
}

/// Context for processing a single failed validation row.
/// Why: Bundles the data needed to create a ValidationErrorRecord, avoiding
/// deeply nested parameter lists. The row position is also the original row
/// because validation never filters or reorders the input.
struct FailedRowContext<'a> {
    row_index: usize,
    value_column: Option<&'a Column>,
}

struct ValidationExecutionContext<'a> {
    df: &'a SharedDataFrame,
    validation: &'a Validation,
    expression: &'a str,
    node: NodeValidationContext<'a>,
    adapter: &'a WhereClauseAdapter,
    fused_result: Option<&'a BooleanChunked>,
    budget: RecordBudget,
}

struct ValidationRenderContext {
    column_name: String,
    display_color: String,
}

/// Process validation results and populate the report.
///
/// Counts failures (false or null) with a bitmap popcount and builds detail
/// records only for the first failures that fit the remaining budget.
/// Returns the exact number of failed rows.
fn apply_validation(
    exec: &ValidationExecutionContext<'_>,
    results: &BooleanChunked,
    findings: &mut ValidationReport,
) -> usize {
    debug_assert_ne!(exec.node.node_id.len(), 0, "node id must not be empty");
    debug_assert_eq!(
        results.len(),
        exec.df.height(),
        "validation results must cover every input row"
    );

    let failed_row_count = results.len().saturating_sub(results.num_trues());
    if failed_row_count == 0 {
        return 0;
    }
    let record_limit = if exec.validation.mode == ValidationMode::Warn {
        exec.budget.warnings
    } else {
        exec.budget.errors
    };
    let render = build_validation_render_context(exec);
    let value_column = exec.df.column(&render.column_name).ok();
    let failed_rows = results
        .iter()
        .enumerate()
        .filter(|(_, valid)| !matches!(valid, Some(true)))
        .map(|(row_index, _)| row_index)
        .take(record_limit);
    for row_index in failed_rows {
        let ctx = FailedRowContext {
            row_index,
            value_column,
        };
        process_failed_row(&ctx, exec, &render, findings);
    }

    failed_row_count
}

fn build_validation_render_context(
    exec: &ValidationExecutionContext<'_>,
) -> ValidationRenderContext {
    // The rule's own `column` (every single-column helper sets it) names the value to
    // report when the frame has it; otherwise the first column the expression reads.
    let declared = exec
        .validation
        .column
        .as_deref()
        .filter(|column| !column.is_empty() && exec.df.column(column).is_ok());
    let column_name = match declared {
        Some(column) => column.to_string(),
        None => exec
            .adapter
            .extract_columns(exec.expression)
            .ok()
            .and_then(|cols| cols.into_iter().next())
            .unwrap_or_else(|| "unknown".to_string()),
    };

    ValidationRenderContext {
        column_name,
        display_color: exec.validation.get_display_color(),
    }
}

fn format_failed_value(column: &Column, row_index: usize) -> String {
    // Reports and CSV exports want the data, not Polars' debug wrappers
    // (`Int64(10)`, `String("ada")`).
    match column.get(row_index).unwrap_or(AnyValue::Null) {
        AnyValue::Null => "null".to_string(),
        AnyValue::String(value) => value.to_string(),
        AnyValue::StringOwned(value) => value.to_string(),
        value => value.to_string(),
    }
}

/// Functional core: a failing cell as a finding may carry it.
///
/// Findings reach `--validation-report`, `--validation-csv`, logs, receipts, and
/// the runner's JSON, so cells of credential columns are masked where they are
/// captured, the same way the fail-mode diagnostic masks them.
pub(crate) fn reportable_cell(column: &str, cell: String) -> String {
    if seaglass_kernel::redaction::is_sensitive_column_name(column) {
        return seaglass_kernel::redaction::REDACTED_VALUE.to_string();
    }
    cell
}

/// Failure text for a rule, falling back to its name when no custom message is set.
pub(crate) fn validation_failure_message(validation: &Validation) -> String {
    let message = validation.error_message.trim();
    if message.is_empty() {
        format!("Validation '{}' failed", validation.name)
    } else {
        message.to_string()
    }
}

/// Handle a single failed validation row based on validation mode.
/// Functional core: Pure result builder — no side effects.
fn process_failed_row(
    ctx: &FailedRowContext<'_>,
    exec: &ValidationExecutionContext<'_>,
    render: &ValidationRenderContext,
    findings: &mut ValidationReport,
) {
    debug_assert_ne!(render.column_name.len(), 0, "column name must not be empty");
    debug_assert_ne!(exec.node.node_id.len(), 0, "node id must not be empty");

    if exec.validation.mode == ValidationMode::Warn {
        findings.warnings.push(format_failed_row_warning(
            &exec.validation.name,
            ctx.row_index,
            &render.column_name,
            &validation_failure_message(exec.validation),
        ));
        return;
    }

    findings.errors.push(ValidationErrorRecord::new_row_level(
        crate::validation::error::RowLevelErrorParams {
            node_id: exec.node.node_id.to_string(),
            node_name: exec.node.node_name.to_string(),
            column: render.column_name.clone(),
            row: Some(ctx.row_index),
            original_row: Some(ctx.row_index),
            value: ctx.value_column.map(|column| {
                reportable_cell(
                    &render.column_name,
                    format_failed_value(column, ctx.row_index),
                )
            }),
            condition: exec.expression.to_string(),
            message: validation_failure_message(exec.validation),
            color: Some(render.display_color.clone()),
            tags: exec.validation.tags.clone(),
        },
    ));
}

/// Process validation results based on mode.
/// Returns the exact number of failed rows that count as violations.
fn process_validation_by_mode(
    exec: &ValidationExecutionContext<'_>,
    results: &BooleanChunked,
    findings: &mut ValidationReport,
) -> usize {
    match exec.validation.mode {
        ValidationMode::Skip => 0,
        ValidationMode::Strict
        | ValidationMode::Fail
        | ValidationMode::Warn
        | ValidationMode::Collect => apply_validation(exec, results, findings),
    }
}

/// Run one aggregate validation; returns how many groups violated it.
fn execute_aggregate_rule(
    exec: &ValidationExecutionContext<'_>,
    findings: &mut ValidationReport,
) -> Result<usize, ExecutorError> {
    let errors = execute_aggregate_validation(AggregateValidationRequest {
        df: exec.df,
        validation: exec.validation,
        node: AggregateValidationNode {
            id: exec.node.node_id,
            name: exec.node.node_name,
        },
    })?;
    let violations_found = errors.len();
    if exec.validation.mode == ValidationMode::Warn {
        findings.warnings.extend(
            errors
                .into_iter()
                .map(|error| format!("Validation '{}': {}", exec.validation.name, error.message())),
        );
    } else {
        findings.errors.extend(errors);
    }
    Ok(violations_found)
}

/// Helper function to parse and execute a single validation.
///
/// Thin orchestrator (<70 lines) that coordinates:
/// 1. Aggregate validation handling (delegated to specialized module)
/// 2. Fused result lookup, or per-rule evaluation via `evaluate_single_rule()`
/// 3. Mode-based processing via `process_validation_by_mode()`
///
/// Returns how many rows (or groups) violated the rule, counting those whose detail
/// records were skipped because the report budget is spent.
fn parse_and_execute_single_validation(
    exec: &ValidationExecutionContext<'_>,
    findings: &mut ValidationReport,
    masks: &mut Vec<(String, BooleanChunked)>,
) -> Result<usize, ExecutorError> {
    debug_assert_ne!(exec.node.node_id.len(), 0, "node id must not be empty");
    debug_assert_ne!(
        exec.node.node_name.trim().len(),
        0,
        "node name must not be empty"
    );

    if contains_aggregate_expression(exec.expression) {
        if exec.validation.scope().is_some() {
            // Grouping only the selected rows would change what the aggregate means.
            return Err(ExecutorError::ValidationFailed(
                "where_clause is not supported on GROUP BY rules; filter the rows in an \
                 earlier node instead"
                    .to_string(),
            ));
        }
        return execute_aggregate_rule(exec, findings);
    }

    let evaluated;
    let results = if let Some(results) = exec.fused_result {
        results
    } else {
        evaluated = evaluate_single_rule(exec.df, exec.adapter, exec.validation, exec.expression)?;
        &evaluated
    };
    // Row-level rule: keep its mask so the rejected-rows sink can name every failing row
    // without re-evaluating the rule.
    if exec.validation.mode != ValidationMode::Skip {
        masks.push((exec.validation.name.clone(), results.clone()));
    }
    Ok(process_validation_by_mode(exec, results, findings))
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
    let counts = findings.issue_counts();
    if !counts.has_violations() {
        "Validation passed".to_string()
    } else {
        format!(
            "Validation found {} errors and {} warnings",
            counts.errors, counts.warnings
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

    #[test]
    fn fail_mode_detail_lists_several_sampled_violations() {
        let mut report = ValidationReport::new();
        for (row, value) in [(1_usize, "-1"), (4, "-9"), (7, "-2"), (9, "-3")] {
            report.add_error_record(ValidationErrorRecord::new_row_level(
                crate::validation::error::RowLevelErrorParams {
                    node_id: NODE_ID.to_string(),
                    node_name: NODE_NAME.to_string(),
                    column: "id".to_string(),
                    row: Some(row),
                    original_row: Some(row),
                    value: Some(value.to_string()),
                    condition: "id > 0".to_string(),
                    message: "id must be positive".to_string(),
                    color: None,
                    tags: Vec::new(),
                },
            ));
        }

        let detail = super::fail_mode_violation_detail(&report, "id > 0");

        assert_eq!(
            detail,
            "; first violations: column 'id', row 1, value '-1'; column 'id', row 4, value '-9'; column 'id', row 7, value '-2'"
        );
    }

    #[test]
    fn fail_mode_detail_ignores_other_conditions() {
        let mut report = ValidationReport::new();
        report.add_error_record(ValidationErrorRecord::new_row_level(
            crate::validation::error::RowLevelErrorParams {
                node_id: NODE_ID.to_string(),
                node_name: NODE_NAME.to_string(),
                column: "name".to_string(),
                row: Some(0),
                original_row: Some(0),
                value: Some(String::new()),
                condition: "name IS NOT NULL".to_string(),
                message: "name must be present".to_string(),
                color: None,
                tags: Vec::new(),
            },
        ));

        assert_eq!(super::fail_mode_violation_detail(&report, "id > 0"), "");
    }

    #[test]
    fn fail_mode_detail_names_row_column_and_value() {
        let record =
            ValidationErrorRecord::new_row_level(crate::validation::error::RowLevelErrorParams {
                node_id: NODE_ID.to_string(),
                node_name: NODE_NAME.to_string(),
                column: "id".to_string(),
                row: Some(1),
                original_row: Some(1),
                value: Some("-1".to_string()),
                condition: "id > 0".to_string(),
                message: "id must be positive".to_string(),
                color: None,
                tags: Vec::new(),
            });

        let detail = super::first_violation_detail(&record);

        assert_eq!(
            detail,
            "; first violation: id must be positive (column 'id', row 1, value '-1')"
        );
    }

    #[test]
    fn fail_mode_detail_masks_sensitive_column_values() {
        let record =
            ValidationErrorRecord::new_row_level(crate::validation::error::RowLevelErrorParams {
                node_id: NODE_ID.to_string(),
                node_name: NODE_NAME.to_string(),
                column: "password".to_string(),
                row: Some(0),
                original_row: Some(0),
                value: Some("hunter2".to_string()),
                condition: "password != 'hunter2'".to_string(),
                message: "password must change".to_string(),
                color: None,
                tags: Vec::new(),
            });

        let detail = super::first_violation_detail(&record);

        assert_eq!(
            detail,
            "; first violation: password must change (column 'password', row 0, value '[REDACTED]')"
        );
        assert!(!detail.contains("hunter2"));
    }

    #[test]
    fn fail_mode_detail_bounds_long_values() {
        let long_value = "x".repeat(super::MAX_FAILURE_VALUE_CHARS + 5);
        let record =
            ValidationErrorRecord::new_row_level(crate::validation::error::RowLevelErrorParams {
                node_id: NODE_ID.to_string(),
                node_name: NODE_NAME.to_string(),
                column: "payload".to_string(),
                row: Some(0),
                original_row: Some(0),
                value: Some(long_value),
                condition: "payload IS NULL".to_string(),
                message: "payload must be present".to_string(),
                color: None,
                tags: Vec::new(),
            });

        let detail = super::first_violation_detail(&record);

        assert!(detail.contains('…'));
        assert_eq!(detail.matches('x').count(), super::MAX_FAILURE_VALUE_CHARS);
    }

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
    fn validations_run_in_their_declared_index_order() -> Result<(), String> {
        // `order`/`index` is documented as the explicit ordering field; the executor used to run
        // rules in list order, so a rule with index 1 ran after one with index 2.
        let source = df!["age" => &[30_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let later = Validation::new("later", "age < 18", "later failed")
            .with_mode(ValidationMode::Collect)
            .with_index(2);
        let earlier = Validation::new("earlier", "age < 18", "earlier failed")
            .with_mode(ValidationMode::Collect)
            .with_index(1);

        let (_, report) = apply_node_validation(&source, &[later, earlier], context())
            .map_err(|error| format!("validation should execute: {error}"))?;

        let messages: Vec<&str> = report.errors.iter().map(|error| error.message()).collect();
        assert_eq!(messages, ["earlier failed", "later failed"]);
        Ok(())
    }

    #[test]
    fn empty_error_message_falls_back_to_the_rule_name() -> Result<(), String> {
        // The expression is the pass predicate, so 30 fails `age < 18`.
        let source = df!["age" => &[30_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let rule =
            Validation::new("adult check", "age < 18", "").with_mode(ValidationMode::Collect);

        let (_, report) = apply_node_validation(&source, &[rule], context())
            .map_err(|error| format!("validation should execute: {error}"))?;

        assert_eq!(report.errors.len(), 1);
        assert_eq!(
            report.errors[0].message(),
            "Validation 'adult check' failed"
        );
        Ok(())
    }

    #[test]
    fn failed_values_render_as_data_not_debug_wrappers() -> Result<(), String> {
        let dataframe = df!["age" => &[Some(10i64), None], "name" => &["ada", "grace"]]
            .map_err(|error| format!("fixture should build: {error}"))?;

        assert_eq!(
            format_failed_value(
                dataframe.column("age").map_err(|error| error.to_string())?,
                0
            ),
            "10"
        );
        assert_eq!(
            format_failed_value(
                dataframe
                    .column("name")
                    .map_err(|error| error.to_string())?,
                1
            ),
            "grace"
        );
        assert_eq!(
            format_failed_value(
                dataframe.column("age").map_err(|error| error.to_string())?,
                1
            ),
            "null"
        );
        Ok(())
    }

    #[test]
    fn collected_findings_mask_cells_of_credential_columns() -> Result<(), String> {
        let source = df![
            "password" => &["hunter2-SECRET", "swordfish-SECRET"],
            "name" => &["ada", "grace"],
        ]
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("source dataframe should build: {error}"))?;
        let rules = [
            Validation::new("pw", "password = 'nothing'", "password rejected")
                .with_mode(ValidationMode::Collect),
            Validation::new("nm", "name = 'nobody'", "name rejected")
                .with_mode(ValidationMode::Collect),
        ];

        let (_, report) = apply_node_validation(&source, &rules, context())
            .map_err(|error| format!("validation should execute: {error}"))?;

        let cells: Vec<(&str, &str)> = report
            .errors
            .iter()
            .filter_map(|error| Some((error.column()?, error.value()?)))
            .collect();
        assert_eq!(
            cells,
            [
                ("password", "[REDACTED]"),
                ("password", "[REDACTED]"),
                ("name", "ada"),
                ("name", "grace"),
            ]
        );
        Ok(())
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

        assert_eq!(report.errors.len(), 0);
        assert_eq!(report.warnings.len(), 1);
        Ok(())
    }

    #[test]
    fn skip_mode_rules_are_not_evaluated_even_when_they_cannot_run() -> Result<(), String> {
        // A skipped rule on a missing column used to be evaluated anyway and recorded as an
        // execution error, although `skip` is documented as "the rule is not evaluated".
        let source = df!["age" => &[40_i64, 60_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let broken = |mode| Validation::new("typo", "agee > 50", "typo").with_mode(mode);

        let (_, skipped) =
            apply_node_validation(&source, &[broken(ValidationMode::Skip)], context())
                .map_err(|error| format!("skipped validation should return cleanly: {error}"))?;
        assert_eq!(skipped.errors.len(), 0, "{:?}", skipped.errors);
        assert_eq!(skipped.warnings.len(), 0, "{:?}", skipped.warnings);

        let (_, collected) =
            apply_node_validation(&source, &[broken(ValidationMode::Collect)], context())
                .map_err(|error| format!("collect validation should return cleanly: {error}"))?;
        assert_eq!(
            collected.errors.len(),
            1,
            "a collected rule on a missing column is an error"
        );
        Ok(())
    }

    #[test]
    fn chunk_reports_shift_rows_in_records_and_warnings() -> Result<(), String> {
        // Streaming validated each chunk on its own, so a chunk's first failing row was row 0
        // whatever chunk it came from.
        let chunk = df!["age" => &[40_i64, 60_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("chunk dataframe should build: {error}"))?;
        let rules = [
            Validation::new("over", "age > 50", "too young").with_mode(ValidationMode::Collect),
            Validation::new("note", "age > 50", "young").with_mode(ValidationMode::Warn),
        ];

        let (_, mut report) = apply_node_validation(&chunk, &rules, context())
            .map_err(|error| format!("chunk validation should execute: {error}"))?;
        assert_eq!(report.rows_checked(), 2);
        assert_eq!(report.errors[0].row(), Some(0));

        offset_report_rows(&mut report, 4);

        assert_eq!(report.errors[0].row(), Some(4));
        assert_eq!(
            report.warnings,
            ["Validation 'note' failed at row 4 (column: age): young"]
        );
        assert_eq!(
            shift_row_warning("Validation 'r': engine said no", 4),
            "Validation 'r': engine said no",
            "warnings without a row are unchanged"
        );
        Ok(())
    }

    #[test]
    fn a_rule_where_clause_limits_the_rows_it_checks() -> Result<(), String> {
        // `where_clause` was accepted on rules and ignored, so `v > 2` scoped to `g = 'b'`
        // also reported the `a` rows.
        let source = df![
            "g" => &[Some("b"), Some("a"), Some("b"), None],
            "v" => &[3_i64, 1, 1, 0],
        ]
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("source dataframe should build: {error}"))?;
        let scoped = |expression: &str| {
            let mut rule = Validation::new("scoped", expression, "too small")
                .with_mode(ValidationMode::Collect);
            rule.where_clause = Some("g = 'b'".to_string());
            rule
        };

        let (_, row_level) = apply_node_validation(&source, &[scoped("v > 2")], context())
            .map_err(|error| format!("scoped rule should execute: {error}"))?;
        let (_, grouped) =
            apply_node_validation(&source, &[scoped("COUNT(*) GROUP BY g >= 1")], context())
                .map_err(|error| format!("scoped GROUP BY rule should return cleanly: {error}"))?;

        let rows: Vec<Option<u64>> = row_level.errors.iter().map(|error| error.row()).collect();
        assert_eq!(
            rows,
            [Some(2)],
            "only the `b` rows are checked; a NULL `g` is not selected"
        );
        assert_eq!(grouped.errors.len(), 1);
        assert!(
            grouped.errors[0]
                .message()
                .contains("where_clause is not supported on GROUP BY rules"),
            "{:?}",
            grouped.errors
        );
        Ok(())
    }

    #[test]
    fn findings_report_the_rule_column_when_one_is_declared() -> Result<(), String> {
        // The report named the alphabetically first column the expression reads (`cost`)
        // and its value, even when the rule declared `column = "price"`.
        let source = df!["price" => &[5_i64], "cost" => &[7_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let rule = |column: Option<&str>| {
            let mut rule = Validation::new("margin", "price > cost", "no margin")
                .with_mode(ValidationMode::Collect);
            rule.column = column.map(str::to_string);
            rule
        };

        let (_, declared) = apply_node_validation(&source, &[rule(Some("price"))], context())
            .map_err(|error| format!("declared-column rule should execute: {error}"))?;
        let (_, undeclared) = apply_node_validation(&source, &[rule(None)], context())
            .map_err(|error| format!("rule should execute: {error}"))?;
        let (_, absent) = apply_node_validation(&source, &[rule(Some("pricee"))], context())
            .map_err(|error| format!("misspelled-column rule should execute: {error}"))?;

        assert_eq!(declared.errors[0].column(), Some("price"));
        assert_eq!(declared.errors[0].value(), Some("5"));
        assert_eq!(undeclared.errors[0].column(), Some("cost"));
        assert_eq!(
            absent.errors[0].column(),
            Some("cost"),
            "a column the frame lacks is ignored"
        );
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

        assert_eq!(report.errors.len(), 0);
        assert_eq!(report.warnings.len(), 0);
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
            rejected_output: None,
            on_failure: seaglass_types::pipeline::config::ValidationFailureMode::Keep,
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
        let mut node =
            crate::schema::Node::new(NODE_ID.try_into().expect("valid fixture ID"), NODE_NAME);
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
    #[test]
    fn sampled_reports_preserve_fail_condition_counts_after_detail_limit() -> Result<(), String> {
        let source = df!["age" => &[40_i64]]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))?;
        let validation = validation("age > 50");
        let (_, single) =
            apply_node_validation(&source, std::slice::from_ref(&validation), context())
                .map_err(|error| format!("fail validation should execute: {error}"))?;
        let mut accumulated = ValidationReport::new();
        for _ in 0..80 {
            accumulated.absorb_bounded(single.clone(), 64);
        }
        assert_eq!(accumulated.errors.len(), 64);
        assert_eq!(accumulated.issue_counts().errors, 80);
        assert_eq!(accumulated.omitted_issue_counts().errors, 16);
        let facts = accumulated
            .try_summary_facts()
            .map_err(|error| error.to_string())?;
        assert_eq!(facts.error_conditions["age > 50"], 80);
        assert_eq!(facts.omitted_issue_counts.errors, 16);
        let mut node =
            crate::schema::Node::new(NODE_ID.try_into().expect("valid fixture ID"), NODE_NAME);
        node.validations.push(validation);
        node.validation_report = Some(accumulated);
        let pipeline = Pipeline::with_nodes(vec![node]);
        let error = ensure_validation_outcome(&pipeline)
            .expect_err("sampling must not hide omitted fail-mode violations");
        assert!(matches!(
            error,
            ExecutorError::ValidationFailed(reason) if reason.contains("80 fail-mode violation")
        ));
        Ok(())
    }

    const OVER_LIMIT_ROW_COUNT: i64 = 25;
    const SMALL_REPORT_LIMIT: usize = 10;
    const ALWAYS_FAILING_RULE: &str = "age > 1000";

    fn all_failing_ages() -> Result<SharedDataFrame, String> {
        let ages: Vec<i64> = (0..OVER_LIMIT_ROW_COUNT).collect();
        df!["age" => ages]
            .map(IntoSharedDataFrame::into_shared)
            .map_err(|error| format!("source dataframe should build: {error}"))
    }

    fn limited_policy(
        max_errors_count: usize,
        max_warnings_count: usize,
    ) -> ValidationExecutionPolicy {
        ValidationExecutionPolicy {
            enabled: true,
            stop_on_error: false,
            max_errors_count,
            max_warnings_count,
            collect_rejects: false,
            split_on_failure: false,
        }
    }

    fn run(
        source: &SharedDataFrame,
        validations: &[Validation],
        policy: ValidationExecutionPolicy,
    ) -> Result<ValidationReport, String> {
        apply_node_validation_with_policy(source, validations, context(), policy)
            .map(|(_, report)| report)
            .map_err(|error| format!("validation should execute: {error}"))
    }

    #[test]
    fn over_limit_rule_keeps_leading_records_and_counts() -> Result<(), String> {
        let source = all_failing_ages()?;
        let collect = [
            Validation::new("collect", ALWAYS_FAILING_RULE, "collect failure")
                .with_mode(ValidationMode::Collect),
        ];
        let warn = [Validation::new("warn", ALWAYS_FAILING_RULE, "warn failure")
            .with_mode(ValidationMode::Warn)];
        let small = limited_policy(SMALL_REPORT_LIMIT, SMALL_REPORT_LIMIT);
        let unbounded = limited_policy(usize::MAX, usize::MAX);
        let total = usize::try_from(OVER_LIMIT_ROW_COUNT).map_err(|error| error.to_string())?;

        let limited = run(&source, &collect, small)?;
        let full = run(&source, &collect, unbounded)?;
        assert_eq!(full.errors.len(), total);
        assert_eq!(
            limited.errors.as_slice(),
            &full.errors[..SMALL_REPORT_LIMIT]
        );
        // The report keeps the leading records but counts every violation: the summary
        // said 100 errors for a rule that failed on thousands of rows.
        assert_eq!(limited.issue_counts().errors, total);
        assert_eq!(
            limited.omitted_issue_counts().errors,
            total - SMALL_REPORT_LIMIT
        );
        assert_eq!(
            limited.error_count_for_condition(ALWAYS_FAILING_RULE),
            total
        );
        let rows: Vec<Option<u64>> = limited
            .errors
            .iter()
            .map(ValidationErrorRecord::row)
            .collect();
        let expected_rows: Vec<Option<u64>> = (0..).take(SMALL_REPORT_LIMIT).map(Some).collect();
        assert_eq!(rows, expected_rows);

        let limited_warnings = run(&source, &warn, small)?;
        let full_warnings = run(&source, &warn, unbounded)?;
        assert_eq!(full_warnings.warnings.len(), total);
        assert_eq!(
            limited_warnings.warnings.as_slice(),
            &full_warnings.warnings[..SMALL_REPORT_LIMIT]
        );
        assert_eq!(limited_warnings.issue_counts().warnings, total);
        assert_eq!(full.omitted_issue_counts().errors, 0);
        Ok(())
    }

    #[test]
    fn fail_marker_survives_exhausted_error_budget() -> Result<(), String> {
        const FAIL_RULE: &str = "age > 5";
        let source = all_failing_ages()?;
        let validations = [
            Validation::new("collect", ALWAYS_FAILING_RULE, "collect failure")
                .with_mode(ValidationMode::Collect),
            Validation::new("fail", FAIL_RULE, "fail failure").with_mode(ValidationMode::Fail),
        ];

        let report = run(&source, &validations, limited_policy(SMALL_REPORT_LIMIT, 1))?;

        assert_eq!(report.errors.len(), SMALL_REPORT_LIMIT);
        let marker = report.errors.last().ok_or("fail marker must be retained")?;
        assert_eq!(marker.condition(), FAIL_RULE);
        assert_eq!(marker.row(), Some(0));
        let mut node =
            crate::schema::Node::new(NODE_ID.try_into().expect("valid fixture ID"), NODE_NAME);
        node.validations.extend(validations);
        node.validation_report = Some(report);
        assert!(ensure_validation_outcome(&Pipeline::with_nodes(vec![node])).is_err());
        Ok(())
    }

    #[test]
    fn failing_rule_does_not_change_records_of_fused_neighbours() -> Result<(), String> {
        let source = all_failing_ages()?;
        let broken = Validation::new("broken", "missing_column > 1", "broken failure")
            .with_mode(ValidationMode::Collect);
        let healthy = Validation::new("healthy", "age > 20", "healthy failure")
            .with_mode(ValidationMode::Collect);
        let policy = limited_policy(usize::MAX, usize::MAX);

        let combined = run(&source, &[broken.clone(), healthy.clone()], policy)?;
        let broken_alone = run(&source, std::slice::from_ref(&broken), policy)?;
        let healthy_alone = run(&source, std::slice::from_ref(&healthy), policy)?;

        assert_eq!(broken_alone.errors.len(), 1);
        assert_eq!(broken_alone.errors[0].row(), None);
        let expected: Vec<ValidationErrorRecord> = broken_alone
            .errors
            .into_iter()
            .chain(healthy_alone.errors)
            .collect();
        assert_eq!(combined.errors, expected);
        Ok(())
    }

    #[test]
    fn stop_on_error_applies_when_error_budget_is_zero() -> Result<(), String> {
        let source = all_failing_ages()?;
        let validations = [
            Validation::new("collect", ALWAYS_FAILING_RULE, "collect failure")
                .with_mode(ValidationMode::Collect),
            Validation::new("warn", ALWAYS_FAILING_RULE, "warn failure")
                .with_mode(ValidationMode::Warn),
        ];
        let policy = ValidationExecutionPolicy {
            stop_on_error: true,
            ..limited_policy(0, SMALL_REPORT_LIMIT)
        };

        let report = run(&source, &validations, policy)?;

        assert_eq!(report.errors.len(), 0);
        assert_eq!(
            report.warnings.len(),
            0,
            "violations without retained records must still stop later rules"
        );
        Ok(())
    }
}
