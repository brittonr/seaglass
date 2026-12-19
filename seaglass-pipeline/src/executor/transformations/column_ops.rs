//! Column-level transformations for the pipeline executor.
//!
//! This module contains transformations that operate on individual columns,
//! including string operations and type conversions.

use crate::executor::ExecutorError;
use crate::expression::transformation_to_expr;
use crate::schema::Transformation;
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use std::collections::HashMap;

fn is_temporal_parse_transformation(type_name: &str) -> bool {
    matches!(
        type_name,
        "ParseDate" | "ToDate" | "ToDateTime" | "DateDiff"
    )
}

fn is_temporal_parse_error(error: &PolarsError) -> bool {
    if matches!(error, PolarsError::InvalidOperation(_)) {
        return true;
    }

    let message = error.to_string();
    message.contains("could not find an appropriate format to parse")
        || (message.contains("conversion from")
            && (message.contains("to `date`") || message.contains("to `datetime")))
}

fn column_transformation_error(
    transformation: &Transformation,
    error: PolarsError,
) -> ExecutorError {
    if is_temporal_parse_transformation(transformation.type_name.as_str())
        && is_temporal_parse_error(&error)
    {
        return ExecutorError::TransformationFailed(format!(
            "Column '{}' contains a value that cannot be converted by {}",
            transformation.column, transformation.type_name
        ));
    }

    ExecutorError::TransformationFailed(format!("Column transformation failed: {error}"))
}

/// Apply a column transformation to a DataFrame.
/// Functional core: pure expression building and DataFrame transformation — no logging or debug instrumentation.
pub fn build_column_transformation(
    df: DataFrame,
    transformation: &Transformation,
) -> Result<DataFrame, ExecutorError> {
    debug_assert_ne!(
        transformation.type_name.as_str().trim().len(),
        0,
        "column transformation type must not be empty"
    );
    debug_assert_eq!(
        df.width(),
        df.get_column_names().len(),
        "DataFrame width must match columns"
    );

    // Auto-cast non-string columns for string transformations
    if is_string_transformation(transformation.type_name.as_str())
        && !transformation.column.is_empty()
    {
        if let Ok(column) = df.column(&transformation.column) {
            if !matches!(column.dtype(), DataType::String) {
                let cast_expr = col(&transformation.column).cast(DataType::String);
                let df_with_cast = df
                    .lazy()
                    .with_column(cast_expr.alias(&transformation.column))
                    .collect_in_memory()
                    .map_err(|e| {
                        ExecutorError::TransformationFailed(format!(
                            "Failed to convert column '{}' to String for {}: {}",
                            transformation.column, transformation.type_name, e
                        ))
                    })?;

                let expr = transformation_to_expr(transformation).map_err(|e| {
                    ExecutorError::TransformationFailed(format!(
                        "Failed to create transformation expression: {e}"
                    ))
                })?;

                return df_with_cast
                    .lazy()
                    .with_column(expr)
                    .collect_in_memory()
                    .map_err(|error| column_transformation_error(transformation, error));
            }
        }
    }

    // Build and apply the transformation expression
    let expr = transformation_to_expr(transformation).map_err(|e| {
        ExecutorError::TransformationFailed(format!(
            "Failed to create transformation expression: {e}"
        ))
    })?;

    df.lazy()
        .with_column(expr)
        .collect_in_memory()
        .map_err(|error| column_transformation_error(transformation, error))
}

/// Apply a column transformation to a DataFrame.
/// Imperative shell: handles debug instrumentation and delegates core work to `build_column_transformation`.
pub fn apply_column_transformation(
    df: DataFrame,
    transformation: &Transformation,
) -> Result<DataFrame, ExecutorError> {
    use crate::debug::TransformationDebugger;

    debug_assert_ne!(
        transformation.type_name.as_str().trim().len(),
        0,
        "column transformation type must not be empty"
    );
    debug_assert_eq!(
        df.width(),
        df.get_column_names().len(),
        "DataFrame width must match columns"
    );

    let empty_parameters = HashMap::new();
    let transformation_parameters = match transformation.params.as_ref() {
        Some(parameters) => parameters,
        None => &empty_parameters,
    };
    TransformationDebugger::log_transformation_start(
        transformation.type_name.as_str(),
        transformation_parameters,
        &df,
    );

    let df_before = if crate::debug::is_debug_enabled() {
        Some(df.clone())
    } else {
        None
    };

    let result = build_column_transformation(df, transformation).inspect_err(|e| {
        let mut error_context = HashMap::new();
        error_context.insert("column".to_string(), transformation.column.clone());
        TransformationDebugger::log_transformation_error(
            transformation.type_name.as_str(),
            &e.to_string(),
            error_context,
        );
    })?;

    if let Some(ref df_before) = df_before {
        TransformationDebugger::log_data_sample(
            "before",
            transformation.type_name.as_str(),
            df_before,
            5,
        );
    }

    Ok(result)
}

/// Check if a transformation is a string transformation that requires string columns
pub fn is_string_transformation(type_name: &str) -> bool {
    matches!(
        type_name,
        "Capitalize"
            | "UpperCase"
            | "LowerCase"
            | "Trim"
            | "Replace"
            | "Substring"
            | "Concatenate"
            | "Length"
            | "Split"
            | "Contains"
            | "StartsWith"
            | "EndsWith"
            | "RemoveNonAlphanumeric"
            | "NormalizeWhitespace"
    )
}

/// Helper function to get condition expression from transformation
pub fn get_condition_expr(transformation: &Transformation) -> Result<Expr, ExecutorError> {
    // Handle WHERE clause - if empty, return a condition that matches all rows
    if let Some(where_clause) = &transformation.where_clause {
        if where_clause.trim().is_empty() {
            // Empty WHERE clause - match all rows (effectively no filtering)
            return Ok(lit(true));
        }
        let adapter = seaglass_sql::WhereClauseAdapter::new();
        return adapter.parse_where_clause(where_clause).map_err(|e| {
            ExecutorError::TransformationFailed(format!("Where clause parse error: {e}"))
        });
    }

    // No WHERE clause - match all rows (effectively no filtering)
    Ok(lit(true))
}
