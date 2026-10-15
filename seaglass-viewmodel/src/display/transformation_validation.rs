//! Pure transformation validation logic (functional core)
//!
//! Contains pure functions for validating transformation parameters,
//! building descriptions, and resolving output modes. These functions
//! have no side effects and are easily testable.

use crate::ports::sql_expression::{
    SeaglassSqlExpressionAdapter, SqlExpressionDiagnostic, SqlExpressionPort, SqlWhereClauseRequest,
};
use seaglass_transformations::factory::TransformationFactory;
use seaglass_types::pipeline::OutputMode;
use std::collections::HashMap;

/// Pure decision for SQL WHERE-clause validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhereClauseValidationPlan {
    /// Empty or whitespace-only clauses need no backend validation.
    SkipEmpty,
    /// Non-empty clauses should be validated by the SQL adapter shell.
    Validate(String),
}

/// Plan WHERE-clause validation without touching backend SQL parsers.
pub fn plan_where_clause_validation(clause: &str) -> WhereClauseValidationPlan {
    let trimmed = clause.trim();
    if trimmed.is_empty() {
        WhereClauseValidationPlan::SkipEmpty
    } else {
        WhereClauseValidationPlan::Validate(trimmed.to_string())
    }
}

/// Validate WHERE clause syntax through the compatibility SQL adapter.
pub fn validate_where_clause(clause: &str) -> Result<(), String> {
    let adapter = SeaglassSqlExpressionAdapter;
    validate_where_clause_with_port(clause, &adapter).map_err(|error| error.message)
}

/// Validate WHERE clause syntax through a backend-neutral SQL expression port.
pub fn validate_where_clause_with_port(
    clause: &str,
    port: &impl SqlExpressionPort,
) -> Result<(), SqlExpressionDiagnostic> {
    match plan_where_clause_validation(clause) {
        WhereClauseValidationPlan::SkipEmpty => Ok(()),
        WhereClauseValidationPlan::Validate(trimmed) => {
            let request = SqlWhereClauseRequest::new(trimmed);
            port.validate_where_clause(&request).map(|_| ())
        }
    }
}

/// Validate a column name against backend-neutral available-column facts.
/// Returns the trimmed name on success, or an error message on failure.
pub fn validate_column_name(value: &str, available_columns: &[String]) -> Result<String, String> {
    let trimmed = value.trim().to_string();
    if !available_columns.iter().any(|column| column == &trimmed) {
        return Err(format!("Column '{trimmed}' not found"));
    }
    Ok(trimmed)
}

/// Inputs used to resolve transformation output behavior.
pub struct OutputModeInput<'a> {
    pub mode: &'a str,
    pub output_column_name: &'a str,
    pub type_name: &'a str,
    pub column: &'a str,
}

/// Resolve an output mode string and optional column name into an OutputMode enum.
/// Functional core: pure mapping with no side effects.
pub fn resolve_output_mode(input: OutputModeInput<'_>) -> OutputMode {
    match input.mode {
        "replace" => OutputMode::Replace,
        "newcolumn" => {
            if input.output_column_name.trim().is_empty() {
                let suggested =
                    TransformationFactory::suggest_column_name(input.type_name, input.column);
                OutputMode::CustomColumn(suggested)
            } else {
                OutputMode::CustomColumn(input.output_column_name.to_string())
            }
        }
        _ => OutputMode::Replace,
    }
}

/// Build a filter description from a WHERE clause string.
/// Returns a human-readable description for the transformation.
pub fn build_filter_description(clause: &str) -> String {
    let trimmed = clause.trim();
    if trimmed.is_empty() {
        return "Filter (no condition)".to_string();
    }
    let short_clause = if trimmed.len() > 30 {
        format!("{}...", &trimmed[..27])
    } else {
        trimmed.to_string()
    };
    format!("Filter: {short_clause}")
}

/// Validate a CSV delimiter string for export transformations
pub fn validate_csv_delimiter(delimiter: &str) -> bool {
    // Allow predefined delimiters
    if matches!(delimiter, "comma" | "semicolon" | "tab" | "pipe" | "custom") {
        return true;
    }

    // Allow single character custom delimiters (but not empty)
    if delimiter.chars().count() == 1 {
        if let Some(char) = delimiter.chars().next() {
            // Reject problematic characters that would break CSV parsing
            !matches!(char, '"' | '\'' | '\n' | '\r')
        } else {
            // Should not happen if count == 1, but handle gracefully
            false
        }
    } else {
        // Reject empty strings and multi-character strings
        false
    }
}

/// Build a summary string from transformation parameters.
/// Takes the first 2 parameters and truncates values longer than 15 characters.
pub fn build_param_summary(params: &HashMap<String, String>) -> String {
    let mut entries: Vec<_> = params.iter().collect();
    entries.sort_unstable_by_key(|(left, _)| *left);
    entries
        .into_iter()
        .take(2)
        .map(|(k, v)| {
            let short_v = if v.len() > 15 {
                format!("{}...", &v[..12])
            } else {
                v.clone()
            };
            format!("{k}={short_v}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Build a description string for a transformation from its type name and parameters.
/// Returns `None` if the parameter summary is empty.
pub fn build_param_description(
    type_name: &str,
    params: &HashMap<String, String>,
) -> Option<String> {
    let summary = build_param_summary(params);
    if summary.is_empty() {
        None
    } else {
        Some(format!("{type_name}: {summary}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        plan_where_clause_validation, validate_column_name, validate_where_clause,
        validate_where_clause_with_port, WhereClauseValidationPlan,
    };
    use crate::ports::sql_expression::{
        SqlExpressionDiagnostic, SqlExpressionPort, SqlWhereClauseRequest, SqlWhereClauseValidation,
    };
    use std::cell::{Cell, RefCell};

    const NO_CALLS: u64 = 0;
    const ONE_CALL: u64 = 1;
    const VALID_WHERE_CLAUSE: &str = "price > 0";
    const PADDED_WHERE_CLAUSE: &str = "  price > 0  ";
    const INVALID_WHERE_CLAUSE: &str = ">>> invalid <<<";
    const ADAPTER_FAILURE: &str = "sql parser unavailable";
    const AGE_COLUMN: &str = "age";
    const NAME_COLUMN: &str = "name";

    struct FakeSqlExpressionPort {
        result: Result<SqlWhereClauseValidation, SqlExpressionDiagnostic>,
        calls: Cell<u64>,
        last_clause: RefCell<Option<String>>,
    }

    impl FakeSqlExpressionPort {
        fn accepting() -> Self {
            Self {
                result: Ok(SqlWhereClauseValidation::new(VALID_WHERE_CLAUSE)),
                calls: Cell::new(NO_CALLS),
                last_clause: RefCell::new(None),
            }
        }

        fn failing(message: &str) -> Self {
            Self {
                result: Err(SqlExpressionDiagnostic::new(message)),
                calls: Cell::new(NO_CALLS),
                last_clause: RefCell::new(None),
            }
        }

        fn calls(&self) -> u64 {
            self.calls.get()
        }

        fn last_clause(&self) -> Option<String> {
            self.last_clause.borrow().clone()
        }
    }

    impl SqlExpressionPort for FakeSqlExpressionPort {
        fn validate_where_clause(
            &self,
            request: &SqlWhereClauseRequest,
        ) -> Result<SqlWhereClauseValidation, SqlExpressionDiagnostic> {
            self.calls.set(self.calls.get().saturating_add(ONE_CALL));
            *self.last_clause.borrow_mut() = Some(request.clause.clone());
            self.result.clone()
        }
    }

    #[test]
    fn plan_where_clause_validation_skips_empty_clause() {
        let plan = plan_where_clause_validation("   ");

        assert_eq!(plan, WhereClauseValidationPlan::SkipEmpty);
    }

    #[test]
    fn plan_where_clause_validation_trims_non_empty_clause() {
        let plan = plan_where_clause_validation(PADDED_WHERE_CLAUSE);

        assert_eq!(
            plan,
            WhereClauseValidationPlan::Validate(VALID_WHERE_CLAUSE.to_string())
        );
    }

    #[test]
    fn validate_where_clause_with_port_accepts_valid_clause() {
        let port = FakeSqlExpressionPort::accepting();

        let result = validate_where_clause_with_port(PADDED_WHERE_CLAUSE, &port);

        assert!(result.is_ok());
        assert_eq!(port.calls(), ONE_CALL);
        assert_eq!(port.last_clause().as_deref(), Some(VALID_WHERE_CLAUSE));
    }

    #[test]
    fn validate_where_clause_with_port_skips_empty_clause() {
        let port = FakeSqlExpressionPort::failing(ADAPTER_FAILURE);

        let result = validate_where_clause_with_port("   ", &port);

        assert!(result.is_ok());
        assert_eq!(port.calls(), NO_CALLS);
    }

    #[test]
    fn validate_where_clause_with_port_returns_adapter_failure() {
        let port = FakeSqlExpressionPort::failing(ADAPTER_FAILURE);

        let error = validate_where_clause_with_port(VALID_WHERE_CLAUSE, &port).unwrap_err();

        assert_eq!(error.message, ADAPTER_FAILURE);
        assert_eq!(port.calls(), ONE_CALL);
    }

    #[test]
    fn validate_column_name_accepts_trimmed_known_column() {
        let available_columns = vec![NAME_COLUMN.to_string(), AGE_COLUMN.to_string()];

        let result = validate_column_name("  age  ", &available_columns)
            .expect("known column should validate");

        assert_eq!(result, AGE_COLUMN);
    }

    #[test]
    fn validate_column_name_rejects_unknown_column() {
        let available_columns = vec![NAME_COLUMN.to_string()];

        let error = validate_column_name(AGE_COLUMN, &available_columns)
            .expect_err("unknown column should fail");

        assert_eq!(error, "Column 'age' not found");
    }

    #[test]
    fn validate_column_name_rejects_empty_available_columns() {
        let error =
            validate_column_name(NAME_COLUMN, &[]).expect_err("empty column facts should fail");

        assert_eq!(error, "Column 'name' not found");
    }

    #[test]
    fn validate_where_clause_compat_adapter_accepts_valid_clause() {
        let result = validate_where_clause(VALID_WHERE_CLAUSE);

        assert!(result.is_ok());
    }

    #[test]
    fn validate_where_clause_compat_adapter_rejects_invalid_clause() {
        let error = validate_where_clause(INVALID_WHERE_CLAUSE).unwrap_err();

        assert!(!error.is_empty());
    }
}
