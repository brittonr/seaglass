//! ComputedColumn transformation — create a new column from a SQL-like expression.
//!
//! # FCIS: Functional Core
//!
//! Pure transformation: parses an expression string via seaglass-sql's
//! sqlparser engine and returns a Polars Expr. The execution engine applies
//! the expr as `lazy_df.with_columns([expr.alias(output_column)])`.
//!
//! # Supported Expressions
//!
//! - Arithmetic: `price * quantity * 1.08`
//! - String functions: `CONCAT(first_name, ' ', last_name)`
//! - Conditional: `CASE WHEN age < 18 THEN 'minor' ELSE 'adult' END`
//! - NULL handling: `COALESCE(preferred_name, first_name)`
//! - Type conversion: `CAST(price AS FLOAT)`
//! - Comparison: `age > 18 AND status = 'active'` (produces boolean column)

use crate::registry::*;
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Maximum expression length to prevent resource exhaustion.
const MAX_EXPRESSION_LENGTH: usize = 10_000;

/// ComputedColumn transformation — evaluate a SQL-like expression to produce a new column.
pub struct ComputedColumnTransformation;

impl ComputedColumnTransformation {
    /// Execute computed-column parsing with an explicit SQL engine.
    pub fn execute_with_engine<E: SqlEngine + ?Sized>(
        &self,
        args: &TransformationArgs,
        sql_engine: &E,
    ) -> Result<Expr, SchemaError> {
        let expression = extract_expression(args)?;
        // The caller applies `expr.alias(output_column)`: an empty name aliases nothing, so the
        // step silently added no column.
        let output_column = args
            .params
            .get("output_column")
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "ComputedColumn".to_string(),
                parameter: "output_column".to_string(),
            })?;
        if output_column.trim().is_empty() {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "output_column".to_string(),
                value: output_column.clone(),
                reason: "Output column name cannot be empty".to_string(),
            });
        }

        debug_assert!(
            expression.len() <= MAX_EXPRESSION_LENGTH,
            "expression length validated before reaching here"
        );

        parse_expression_with_engine(sql_engine, expression)
    }

    /// Execute computed-column parsing with an explicit SQL timestamp context.
    pub fn execute_at(
        &self,
        args: &TransformationArgs,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> Result<Expr, SchemaError> {
        let engine = seaglass_sql::engine::create_engine_at(now_utc);
        self.execute_with_engine(args, &engine)
    }

    /// Validate computed-column parameters with an explicit SQL engine.
    pub fn validate_params_with_engine<E: SqlEngine + ?Sized>(
        &self,
        params: &HashMap<String, String>,
        sql_engine: &E,
    ) -> Result<(), ParamValidationError> {
        super::reject_unknown_row_params(params, &["expression", "output_column"])?;
        validate_expression_param_with_engine(params, sql_engine)?;
        validate_output_column_param(params)?;
        Ok(())
    }

    /// Validate computed-column parameters with an explicit SQL timestamp context.
    pub fn validate_params_at(
        &self,
        params: &HashMap<String, String>,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), ParamValidationError> {
        let engine = seaglass_sql::engine::create_engine_at(now_utc);
        self.validate_params_with_engine(params, &engine)
    }
}

impl TransformationDefinition for ComputedColumnTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ComputedColumn".to_string(),
            category: TransformationCategory::Data,
            description: "Create a new column from a SQL-like expression".to_string(),
            parameters: metadata_parameters(),
            output_modes: vec![OutputMode::NewColumn],
            examples: metadata_examples(),
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let engine = seaglass_sql::engine::create_engine();
        self.execute_with_engine(args, &engine)
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        let engine = seaglass_sql::engine::create_engine();
        self.validate_params_with_engine(params, &engine)
    }
}

/// Extract and validate the expression string from args.
fn extract_expression(args: &TransformationArgs) -> Result<String, SchemaError> {
    debug_assert!(args.params.len() <= args.params.capacity());
    debug_assert!(args.params.keys().all(|key| !key.trim().is_empty()));
    let expression =
        args.params
            .get("expression")
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "ComputedColumn".to_string(),
                parameter: "expression".to_string(),
            })?;

    if expression.trim().is_empty() {
        return Err(SchemaError::InvalidParameterValue {
            parameter: "expression".to_string(),
            value: expression.clone(),
            reason: "Expression cannot be empty".to_string(),
        });
    }

    if expression.len() > MAX_EXPRESSION_LENGTH {
        return Err(SchemaError::InvalidParameterValue {
            parameter: "expression".to_string(),
            value: format!("({} chars)", expression.len()),
            reason: format!(
                "Expression exceeds maximum length of {MAX_EXPRESSION_LENGTH} characters"
            ),
        });
    }

    Ok(expression.clone())
}

fn parse_expression_with_engine<E: SqlEngine + ?Sized>(
    sql_engine: &E,
    expression: String,
) -> Result<Expr, SchemaError> {
    sql_engine
        .parse_to_polars(&expression)
        .map_err(|e| SchemaError::InvalidParameterValue {
            parameter: "expression".to_string(),
            value: expression,
            reason: format!("Expression parse error: {e}"),
        })
}

/// Validate the expression parameter exists and is parseable with an explicit SQL engine.
fn validate_expression_param_with_engine<E: SqlEngine + ?Sized>(
    params: &HashMap<String, String>,
    sql_engine: &E,
) -> Result<(), ParamValidationError> {
    debug_assert!(params.len() <= params.capacity());
    debug_assert!(params.keys().all(|key| !key.trim().is_empty()));
    let expression =
        params
            .get("expression")
            .ok_or_else(|| ParamValidationError::InvalidParameter {
                parameter: "expression".to_string(),
                message: "Expression is required".to_string(),
            })?;

    if expression.trim().is_empty() {
        return Err(ParamValidationError::InvalidParameter {
            parameter: "expression".to_string(),
            message: "Expression cannot be empty".to_string(),
        });
    }

    if expression.len() > MAX_EXPRESSION_LENGTH {
        return Err(ParamValidationError::InvalidParameter {
            parameter: "expression".to_string(),
            message: format!(
                "Expression exceeds maximum length of {MAX_EXPRESSION_LENGTH} characters"
            ),
        });
    }

    let validated_expr = sql_engine.parse_to_polars(expression).map_err(|e| {
        ParamValidationError::InvalidParameter {
            parameter: "expression".to_string(),
            message: format!("Invalid expression: {e}"),
        }
    })?;
    debug_assert!(!format!("{validated_expr:?}").is_empty());

    Ok(())
}

/// Validate the output_column parameter.
fn validate_output_column_param(
    params: &HashMap<String, String>,
) -> Result<(), ParamValidationError> {
    let output_column =
        params
            .get("output_column")
            .ok_or_else(|| ParamValidationError::InvalidParameter {
                parameter: "output_column".to_string(),
                message: "Output column name is required".to_string(),
            })?;

    if output_column.trim().is_empty() {
        return Err(ParamValidationError::InvalidParameter {
            parameter: "output_column".to_string(),
            message: "Output column name cannot be empty".to_string(),
        });
    }

    Ok(())
}

/// Build parameter definitions for metadata.
fn metadata_parameters() -> Vec<ParameterDef> {
    vec![
        ParameterDef {
            name: "expression".to_string(),
            param_type: ParameterType::String,
            required: true,
            default_value: None,
            description:
                "SQL-like expression (e.g., price * quantity, CONCAT(first_name, ' ', last_name))"
                    .to_string(),
            validation: None,
            ui_hint: UiHint::SqlAutocomplete,
        },
        ParameterDef {
            name: "output_column".to_string(),
            param_type: ParameterType::String,
            required: true,
            default_value: None,
            description: "Name for the new computed column".to_string(),
            validation: None,
            ui_hint: UiHint::TextField,
        },
    ]
}

/// Build example entries for metadata.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn metadata_examples() -> Vec<Example> {
    vec![
        Example {
            input: "price: 10.0, quantity: 5".to_string(),
            params: {
                let mut map = HashMap::new();
                map.insert("expression".to_string(), "price * quantity".to_string());
                map.insert("output_column".to_string(), "total".to_string());
                map
            },
            output: "price: 10.0, quantity: 5, total: 50.0".to_string(),
            description: Some("Multiply two columns to compute total".to_string()),
        },
        Example {
            input: "first_name: John, last_name: Doe".to_string(),
            params: {
                let mut map = HashMap::new();
                map.insert(
                    "expression".to_string(),
                    "CONCAT(first_name, ' ', last_name)".to_string(),
                );
                map.insert("output_column".to_string(), "full_name".to_string());
                map
            },
            output: "first_name: John, last_name: Doe, full_name: John Doe".to_string(),
            description: Some("Concatenate first and last name".to_string()),
        },
    ]
}

#[cfg(test)]
mod tests;
