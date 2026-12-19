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
        // Text is parsed as a whole number first, which keeps every digit of ids beyond
        // 2^53. Numeric text with a fraction or an exponent ("12.9", "1e3") fails that
        // parse, so it falls back to a float parse truncated toward zero, the same rule
        // float columns already follow. NaN, infinities, and out-of-range values stay null.
        let source = trim_text_column(col(&args.column));
        Ok(coalesce(&[
            source.clone().cast(DataType::Int64),
            source.cast(DataType::Float64).cast(DataType::Int64),
        ]))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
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
        Ok(trim_text_column(col(&args.column)).cast(DataType::Float64))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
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
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

fn trim_text_column(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if !column.dtype().is_string() {
                return Ok(column);
            }
            let name = column.name().clone();
            let values: Vec<Option<String>> = column
                .str()?
                .iter()
                .map(|value| value.map(|text| text.trim().to_string()))
                .collect();
            Ok(Series::new(name, values).into_column())
        },
        |_, field| Ok(field.clone()),
    )
}

fn numeric_boolean_column(expr: Expr) -> Expr {
    expr.map(
        |column| {
            let name = column.name().clone();
            if matches!(
                column.dtype(),
                DataType::Date | DataType::Datetime(_, _) | DataType::Time
            ) {
                return Err(PolarsError::InvalidOperation(
                    format!(
                        "ToBoolean needs a text, numeric, or boolean column, but column '{}' \
                         holds {}; use FormatDate to render a temporal column as text first",
                        column.name(),
                        column.dtype()
                    )
                    .into(),
                ));
            }
            if column.dtype().is_bool() {
                return Ok(column);
            }
            if !column.dtype().is_numeric() {
                return Ok(BooleanChunked::full_null(name, column.len()).into_column());
            }
            let values: Vec<Option<bool>> = column
                .cast(&DataType::Float64)?
                .f64()?
                .iter()
                .map(|value| {
                    value.and_then(|value| match value {
                        0.0 => Some(false),
                        1.0 => Some(true),
                        _ => None,
                    })
                })
                .collect();
            Ok(BooleanChunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
    )
}

fn boolean_value_lists(
    params: &HashMap<String, String>,
) -> (Vec<String>, Vec<String>) {
    let true_values = params
        .get("true_values")
        .map(String::as_str)
        .unwrap_or("true,yes,1,y,t");
    let false_values = params
        .get("false_values")
        .map(String::as_str)
        .unwrap_or("false,no,0,n,f");
    let normalize = |values: &str| {
        values
            .split(',')
            .map(|value| value.trim().to_lowercase())
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
    };
    (normalize(true_values), normalize(false_values))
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
        let (true_list, false_list) = boolean_value_lists(&args.params);
        if let Some(value) = true_list.iter().find(|value| false_list.contains(value)) {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "true_values".to_string(),
                value: value.clone(),
                reason: "must not overlap false_values".to_string(),
            });
        }

        let numeric = numeric_boolean_column(col(&args.column));

        // Compare as text, so `Yes`, ` y `, and a numeric 0/1 column all convert.
        let spelling = col(&args.column)
            .cast(DataType::String)
            .str()
            .strip_chars(lit(NULL))
            .str()
            .to_lowercase();

        // Build expression to map string values to boolean
        let mut expr = lit(Null {}).cast(DataType::Boolean);

        // Map true values
        for val in true_list {
            expr = when(spelling.clone().eq(lit(val)))
                .then(lit(true))
                .otherwise(expr);
        }

        // Map false values
        for val in false_list {
            expr = when(spelling.clone().eq(lit(val)))
                .then(lit(false))
                .otherwise(expr);
        }

        Ok(coalesce(&[numeric, expr]))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // All parameters are optional with defaults, but undeclared keys are ignored by
        // execute and must not validate.
        if let Some(key) = params
            .keys()
            .find(|key| !matches!(key.as_str(), "true_values" | "false_values"))
        {
            return Err(ParamValidationError::InvalidParameter {
                parameter: key.clone(),
                message: "unknown parameter".to_string(),
            });
        }
        let (true_list, false_list) = boolean_value_lists(params);
        if let Some(value) = true_list.iter().find(|value| false_list.contains(value)) {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "true_values".to_string(),
                message: format!("must not overlap false_values at '{value}'"),
            });
        }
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
