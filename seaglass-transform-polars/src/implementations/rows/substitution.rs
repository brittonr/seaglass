//! Functional core: expression-based value mapping transformation

use crate::registry::{
    ComputationalComplexity, Example, ExecutionTimeCategory, MemoryHints, OutputMode,
    ParamValidationError, ParameterDef, ParameterType, PerformanceHints, TransformationArgs,
    TransformationCategory, TransformationDefinition, TransformationMetadata, UiHint,
};
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// ValueMapExpr transformation - map values using SQL CASE expressions
/// This provides a more powerful and consistent alternative to JSON-based mapping
pub struct ValueMapExprTransformation;

impl TransformationDefinition for ValueMapExprTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ValueMapExpr".to_string(),
            category: TransformationCategory::Data,
            description:
                "Map values using SQL CASE expressions for powerful conditional logic".to_string(),
            parameters: vec![ParameterDef {
                name: "expression".to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: Some("CASE column_name WHEN 'value1' THEN 'result1' WHEN 'value2' THEN 'result2' ELSE 'default' END".to_string()),
                description: "CASE expression for value mapping (e.g., CASE status WHEN 'active' THEN 1 WHEN 'inactive' THEN 0 ELSE -1 END)".to_string(),
                validation: None,
                ui_hint: UiHint::ExpressionBuilder,
            }],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![
                Example {
                    input: "status: active".to_string(),
                    params: {
                        let mut map = HashMap::new();
                        map.insert(
                            "expression".to_string(),
                            "CASE status WHEN 'active' THEN 1 WHEN 'inactive' THEN 0 ELSE -1 END"
                                .to_string(),
                        );
                        map
                    },
                    output: "status: 1".to_string(),
                    description: Some("Map status values to numeric codes".to_string()),
                },
                Example {
                    input: "grade: B".to_string(),
                    params: {
                        let mut map = HashMap::new();
                        map.insert("expression".to_string(), "CASE grade WHEN 'A' THEN 4.0 WHEN 'B' THEN 3.0 WHEN 'C' THEN 2.0 WHEN 'D' THEN 1.0 ELSE 0.0 END".to_string());
                        map
                    },
                    output: "grade: 3.0".to_string(),
                    description: Some("Convert letter grades to GPA points".to_string()),
                },
                Example {
                    input: "priority: high".to_string(),
                    params: {
                        let mut map = HashMap::new();
                        map.insert("expression".to_string(), "CASE WHEN priority = 'critical' THEN 1 WHEN priority = 'high' THEN 2 WHEN priority = 'medium' THEN 3 WHEN priority = 'low' THEN 4 ELSE 5 END".to_string());
                        map
                    },
                    output: "priority: 2".to_string(),
                    description: Some(
                        "Map priority names to numeric levels using complex conditions".to_string(),
                    ),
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
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let expression_str =
            args.params
                .get("expression")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "ValueMapExpr".to_string(),
                    parameter: "expression".to_string(),
                })?;

        // Parse via the new sqlparser-based engine
        let parsed = seaglass_sql::parse_sql(expression_str).map_err(|e| {
            SchemaError::InvalidParameterValue {
                parameter: "expression".to_string(),
                value: expression_str.clone(),
                reason: format!("Invalid expression: {e}"),
            }
        })?;

        // Replace column references with the actual column
        let replaced = replace_column_refs(parsed.as_sqlparser_expr(), &args.column);

        // Convert to Polars expression via the new translator
        seaglass_sql::engine::polars_translator::translate(&replaced).map_err(|e| {
            SchemaError::InvalidParameterValue {
                parameter: "expression".to_string(),
                value: expression_str.clone(),
                reason: format!("Failed to convert expression: {e}"),
            }
        })
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("expression") {
            return Err(ParamValidationError::MissingParameter(
                "expression".to_string(),
            ));
        }

        // Validate expression syntax via the new engine
        if let Some(expression_str) = params.get("expression") {
            if let Err(e) = seaglass_sql::parse_sql(expression_str) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "expression".to_string(),
                    message: format!("Invalid expression syntax: {e}"),
                });
            }
        }

        Ok(())
    }
}

// Replace generic column references in the sqlparser expression with the actual column name.
//
// Walks the AST recursively, replacing Identifier nodes named "column_name" or "column"
// (or matching the target column) with the actual column name.
include!("substitution/rewrite.rs");
