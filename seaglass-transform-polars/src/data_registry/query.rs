//! SqlQuery transformation — execute full SQL against the node's input data.
//!
//! # FCIS: Functional Core (metadata + validation only)
//!
//! This module defines the SqlQuery transformation type and its metadata.
//! Actual SQL execution is handled by the executor in seaglass-core, which
//! has access to DataFusion's NativeEngine. Like Filter, Sort, and Deduplicate,
//! `execute()` returns `lit(true)` — the real work happens in the executor's
//! `apply_row_operation()` dispatch.
//!
//! # Why a Row Operation?
//!
//! SQL queries reshape the entire DataFrame (new columns, aggregations, joins).
//! This cannot be expressed as a single column expression. The executor
//! materializes the LazyFrame, feeds it to DataFusion, and returns the result.
//!
//! # Platform Availability
//!
//! DataFusion does not compile to wasm32. The transformation registers on all
//! platforms (the UI can display it and validate parameters), but execution
//! returns an error on WASM with a clear message.
//!
//! # Performance Note (Napkin Math)
//!
//! For a 1M-row DataFrame:
//! - Arrow IPC serialization (Polars → DataFusion): ~10ms
//! - SQL execution: depends on query (simple SELECT: ~5ms, GROUP BY: ~50ms, JOIN: ~100ms)
//! - Arrow IPC deserialization (DataFusion → Polars): ~10ms
//! - SessionContext creation: ~5ms
//! - Total overhead vs. native Polars: ~25-125ms per SqlQuery step
//!
//! SqlQuery is an ETL-time transformation, not a hot-path operation. The overhead
//! is acceptable for the flexibility of full SQL (JOINs, CTEs, window functions).

use crate::registry::*;
use polars::prelude::*;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// SqlQuery transformation — run a full SQL query against pipeline data.
///
/// The input DataFrame is registered as a table (default name: "input"),
/// and the SQL query executes against it via DataFusion. The query result
/// replaces the node's output DataFrame entirely.
///
/// # Parameters
///
/// | Name | Required | Default | Description |
/// |------|----------|---------|-------------|
/// | `query` | yes | — | SQL query string (SELECT ... FROM input ...) |
/// | `table_name` | no | `"input"` | Name for the auto-registered input table |
pub struct SqlQueryTransformation;

impl TransformationDefinition for SqlQueryTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "SqlQuery".to_string(),
            category: TransformationCategory::Data,
            description: "Execute a SQL query against the current data".to_string(),
            parameters: metadata_parameters(),
            output_modes: vec![OutputMode::Replace],
            examples: metadata_examples(),
            validation_rules: vec![],
            performance_hints: metadata_performance_hints(),
            memory_hints: metadata_memory_hints(),
        }
    }

    fn execute(
        &self,
        _args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        // Row operation pattern: return a dummy expression.
        // The executor handles actual SQL execution via DataFusion.
        Ok(lit(true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_query_params(params)?;
        validate_params_query(params)?;
        validate_params_additional_tables(params)?;
        validate_params_table_name(params)?;
        Ok(())
    }
}

fn reject_unknown_query_params(
    params: &HashMap<String, String>,
) -> Result<(), ParamValidationError> {
    if let Some(key) = params
        .keys()
        .find(|key| !["query", "table_name", "additional_tables"].contains(&key.as_str()))
    {
        return Err(ParamValidationError::InvalidParameter {
            parameter: key.clone(),
            message: "unknown parameter".to_string(),
        });
    }
    Ok(())
}

/// Helper for validating query parameter
fn validate_params_query(params: &HashMap<String, String>) -> Result<(), ParamValidationError> {
    // Require non-empty query
    let query = params
        .get("query")
        .ok_or_else(|| ParamValidationError::InvalidParameter {
            parameter: "query".to_string(),
            message: "SQL query is required".to_string(),
        })?;

    if query.trim().is_empty() {
        return Err(ParamValidationError::InvalidParameter {
            parameter: "query".to_string(),
            message: "SQL query cannot be empty".to_string(),
        });
    }

    Ok(())
}

/// Helper for validating additional_tables parameter
fn validate_params_additional_tables(
    params: &HashMap<String, String>,
) -> Result<(), ParamValidationError> {
    // Validate additional_tables JSON if provided
    if let Some(additional) = params.get("additional_tables") {
        let table_map: std::result::Result<std::collections::HashMap<String, String>, _> =
            serde_json::from_str(additional);
        match table_map {
            Ok(map) => {
                debug_assert!(map.keys().all(|key| !key.trim().is_empty()));
                debug_assert!(map.values().all(|value| !value.trim().is_empty()));
                for sql_name in map.keys() {
                    validate_params_sql_identifier(IdentifierValidation {
                        candidate: sql_name,
                        parameter: "additional_tables",
                    })?;
                }
            }
            Err(e) => {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "additional_tables".to_string(),
                    message: format!("must be a JSON object mapping table names to node IDs: {e}"),
                });
            }
        }
    }
    Ok(())
}

/// Helper for validating table_name parameter
fn validate_params_table_name(
    params: &HashMap<String, String>,
) -> Result<(), ParamValidationError> {
    // Validate table_name is a valid SQL identifier if provided
    if let Some(table_name) = params.get("table_name") {
        let name = table_name.trim();
        if name.is_empty() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "table_name".to_string(),
                message: "table name cannot be empty".to_string(),
            });
        }
        validate_params_sql_identifier(IdentifierValidation {
            candidate: name,
            parameter: "table_name",
        })?;
    }
    Ok(())
}

struct IdentifierValidation<'a> {
    candidate: &'a str,
    parameter: &'static str,
}

/// Helper for validating SQL identifiers
fn validate_params_sql_identifier(
    request: IdentifierValidation<'_>,
) -> Result<(), ParamValidationError> {
    // SQL identifiers: start with letter or underscore, contain only alphanumeric + underscore
    let is_valid_identifier = request
        .candidate
        .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && request
            .candidate
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !is_valid_identifier {
        return Err(ParamValidationError::InvalidParameter {
            parameter: request.parameter.to_string(),
            message: format!(
                "'{}' is not a valid SQL identifier (use letters, digits, underscores)",
                request.candidate
            ),
        });
    }
    Ok(())
}

/// Helper for building metadata parameters
fn metadata_parameters() -> Vec<ParameterDef> {
    vec![
        ParameterDef {
            name: "query".to_string(),
            param_type: ParameterType::String,
            required: true,
            default_value: None,
            description: "SQL query (e.g., SELECT name, SUM(amount) FROM input GROUP BY name)"
                .to_string(),
            validation: None,
            ui_hint: UiHint::SqlQueryEditor,
        },
        ParameterDef {
            name: "table_name".to_string(),
            param_type: ParameterType::String,
            required: false,
            default_value: Some("input".to_string()),
            description: "Name for the input table in SQL (default: input)".to_string(),
            validation: None,
            ui_hint: UiHint::TextField,
        },
        ParameterDef {
            name: "additional_tables".to_string(),
            param_type: ParameterType::String,
            required: false,
            default_value: None,
            description: "JSON map of SQL table names to pipeline node IDs \
                (e.g., {\"ref_data\": \"node_1\"}) for cross-node JOINs"
                .to_string(),
            validation: None,
            ui_hint: UiHint::TextArea,
        },
    ]
}

/// Helper for building metadata examples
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
            input: "name: Alice, dept: eng, salary: 100000".to_string(),
            params: {
                let mut map = HashMap::new();
                map.insert(
                    "query".to_string(),
                    "SELECT dept, AVG(salary) as avg_salary FROM input GROUP BY dept".to_string(),
                );
                map
            },
            output: "dept: eng, avg_salary: 100000".to_string(),
            description: Some("Aggregate salaries by department".to_string()),
        },
        Example {
            input: "id: 1, value: 42".to_string(),
            params: {
                let mut map = HashMap::new();
                map.insert(
                    "query".to_string(),
                    "SELECT *, value * 2 as doubled FROM input WHERE value > 10".to_string(),
                );
                map
            },
            output: "id: 1, value: 42, doubled: 84".to_string(),
            description: Some("Filter and add computed column".to_string()),
        },
    ]
}

/// Helper for building metadata performance hints
fn metadata_performance_hints() -> PerformanceHints {
    PerformanceHints {
        execution_time: ExecutionTimeCategory::Moderate,
        complexity: ComputationalComplexity::Expensive,
        parallel_safe: false,
        cache_friendly: false,
        io_bound: false,
    }
}

/// Helper for building metadata memory hints
const fn metadata_memory_hints() -> MemoryHints {
    MemoryHints {
        base_overhead_per_row: 64,
        temporary_overhead_factor: 3.0, // IPC roundtrip doubles data + DataFusion working memory
        streaming_friendly: false,
        memory_pressure: MemoryPressure::High,
        cache_intermediate: false,
    }
}

#[cfg(test)]
mod tests;
