//! Functional core: pure type conversion transformation logic

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// ToInt transformation - convert to integer
pub struct ToIntTransformation;

impl TransformationDefinition for ToIntTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ToInt".to_string(),
            category: TransformationCategory::DataType,
            description: "Convert column to integer type".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "123.45".to_string(),
                params: HashMap::new(),
                output: "123".to_string(),
                description: Some("Convert to integer (truncates decimals)".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(col(&args.column).cast(DataType::Int64))
    }

    fn validate_params(
        &self,
        _params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        Ok(())
    }
}

/// ToFloat transformation - convert to float
pub struct ToFloatTransformation;

impl TransformationDefinition for ToFloatTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ToFloat".to_string(),
            category: TransformationCategory::DataType,
            description: "Convert column to float type".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "123".to_string(),
                params: HashMap::new(),
                output: "123.0".to_string(),
                description: Some("Convert to floating point".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(col(&args.column).cast(DataType::Float64))
    }

    fn validate_params(
        &self,
        _params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        Ok(())
    }
}

/// ToString transformation - convert to string
pub struct ToStringTransformation;

impl TransformationDefinition for ToStringTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ToString".to_string(),
            category: TransformationCategory::DataType,
            description: "Convert column to string type".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "123".to_string(),
                params: HashMap::new(),
                output: "\"123\"".to_string(),
                description: Some("Convert to string".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(col(&args.column).cast(DataType::String))
    }

    fn validate_params(
        &self,
        _params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        Ok(())
    }
}

/// ToBoolean transformation - convert to boolean
pub struct ToBooleanTransformation;

impl TransformationDefinition for ToBooleanTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ToBoolean".to_string(),
            category: TransformationCategory::DataType,
            description: "Convert column to boolean type".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "true_values".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: Some("true,yes,1,y,t".to_string()),
                    description: "Comma-separated values to treat as true".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
                ParameterDef {
                    name: "false_values".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: Some("false,no,0,n,f".to_string()),
                    description: "Comma-separated values to treat as false".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "yes".to_string(),
                params: HashMap::new(),
                output: "true".to_string(),
                description: Some("Convert string to boolean".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Get true/false values with defaults
        let true_values = args
            .params
            .get("true_values")
            .map(|s| s.as_str())
            .unwrap_or("true,yes,1,y,t");

        let false_values = args
            .params
            .get("false_values")
            .map(|s| s.as_str())
            .unwrap_or("false,no,0,n,f");

        // Split values into lists
        let true_list: Vec<&str> = true_values.split(',').map(|s| s.trim()).collect();
        let false_list: Vec<&str> = false_values.split(',').map(|s| s.trim()).collect();

        // Build expression to map string values to boolean
        let mut expr = lit(Null {}).cast(DataType::Boolean);

        // Map true values
        for val in true_list {
            expr = when(col(&args.column).eq(lit(val)))
                .then(lit(true))
                .otherwise(expr);
        }

        // Map false values
        for val in false_list {
            expr = when(col(&args.column).eq(lit(val)))
                .then(lit(false))
                .otherwise(expr);
        }

        Ok(expr)
    }

    fn validate_params(
        &self,
        _params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // All parameters are optional with defaults
        Ok(())
    }
}

/// Build all Polars-backed type transformations in deterministic registration order.
pub fn type_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("ToInt", Box::new(ToIntTransformation)),
        ("ToFloat", Box::new(ToFloatTransformation)),
        ("ToString", Box::new(ToStringTransformation)),
        ("ToBoolean", Box::new(ToBooleanTransformation)),
    ]
}
