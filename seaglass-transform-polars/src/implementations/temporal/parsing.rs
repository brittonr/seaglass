//! Functional core: date parsing and formatting transformations
//!
//! This module provides transformations for converting between strings and dates:
//! - ParseDate: Convert strings to dates using a format string
//! - FormatDate: Convert dates to strings using a format string

use super::common::*;
use polars::prelude::NULL;

/// ParseDate transformation - parse string to date using specified format
pub struct ParseDateTransformation;

impl TransformationDefinition for ParseDateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ParseDate".to_string(),
            category: TransformationCategory::DateTime,
            description: "Parse string to date using specified format".to_string(),
            parameters: vec![ParameterDef {
                name: "format".to_string(),
                param_type: ParameterType::DateFormat,
                required: true,
                default_value: None,
                description: "Date format string (e.g., %Y-%m-%d)".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: {
                    let mut map = std::collections::HashMap::new();
                    map.insert("format".to_string(), "%Y-%m-%d".to_string());
                    map
                },
                output: "2023-12-25".to_string(),
                description: Some("Parse date string".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        let format = args.params.get("format").ok_or_else(|| {
            seaglass_types::errors::SchemaError::MissingParameter {
                transformation: "ParseDate".to_string(),
                parameter: "format".to_string(),
            }
        })?;

        validate_strftime_format("ParseDate", format)?;

        Ok(text_operand(&args.column, "ParseDate")
            .str()
            .strip_chars(lit(NULL))
            .str()
            .to_date(strptime_options_with_format(format)))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_temporal_params(params, &["format"])?;
        let format = params
            .get("format")
            .ok_or_else(|| ParamValidationError::MissingParameter("format".to_string()))?;
        super::common::validate_strftime_format("ParseDate", format).map_err(|error| {
            ParamValidationError::InvalidParameter {
                parameter: "format".to_string(),
                message: error.to_string(),
            }
        })?;
        Ok(())
    }
}

/// FormatDate transformation - format date to string using specified format
pub struct FormatDateTransformation;

impl TransformationDefinition for FormatDateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "FormatDate".to_string(),
            category: TransformationCategory::DateTime,
            description: "Format date to string using specified format".to_string(),
            parameters: vec![ParameterDef {
                name: "format".to_string(),
                param_type: ParameterType::DateFormat,
                required: true,
                default_value: None,
                description: "Output format string (e.g., %Y-%m-%d)".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "2023-12-25 (date)".to_string(),
                params: {
                    let mut map = std::collections::HashMap::new();
                    map.insert("format".to_string(), "%B %d, %Y".to_string());
                    map
                },
                output: "December 25, 2023".to_string(),
                description: Some("Format date to readable string".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::Date)],
            performance_hints: default_performance_hints(),
            memory_hints: default_memory_hints(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        let format = args.params.get("format").ok_or_else(|| {
            seaglass_types::errors::SchemaError::MissingParameter {
                transformation: "FormatDate".to_string(),
                parameter: "format".to_string(),
            }
        })?;
        // An empty format writes an empty string for every value and `%Q` fails only at
        // collect; refuse both before any row is read, like the parsing transformations.
        super::common::validate_strftime_format("FormatDate", format)?;

        Ok(temporal_operand(&args.column, "FormatDate")
            .dt()
            .to_string(format))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_temporal_params(params, &["format"])?;
        let format = params
            .get("format")
            .ok_or_else(|| ParamValidationError::MissingParameter("format".to_string()))?;
        super::common::validate_strftime_format("FormatDate", format).map_err(|error| {
            ParamValidationError::InvalidParameter {
                parameter: "format".to_string(),
                message: error.to_string(),
            }
        })?;
        Ok(())
    }
}
