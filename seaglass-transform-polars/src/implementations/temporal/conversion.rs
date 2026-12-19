//! Functional core: date type conversion transformations
//!
//! This module provides transformations for converting between different data types and dates:
//! - ToDate: Convert value to date type with optional format
//! - ToDateTime: Convert value to datetime type with optional format

use super::common::*;
use polars::prelude::NULL;

/// ToDate transformation - convert value to date type
pub struct ToDateTransformation;

impl TransformationDefinition for ToDateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ToDate".to_string(),
            category: TransformationCategory::DateTime,
            description: "Convert column to date type".to_string(),
            parameters: vec![ParameterDef {
                name: "format".to_string(),
                param_type: ParameterType::DateFormat,
                required: false,
                default_value: Some("%Y-%m-%d".to_string()),
                description: "Date format for parsing strings (optional)".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: std::collections::HashMap::new(),
                output: "2023-12-25".to_string(),
                description: Some("Convert to date type".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        // Get format parameter, use default if not provided
        let format = args
            .params
            .get("format")
            .map(|s| s.as_str())
            .unwrap_or("%Y-%m-%d");
        validate_strftime_format("ToDate", format)?;

        Ok(text_operand(&args.column, "ToDate")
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
            .map(String::as_str)
            .unwrap_or("%Y-%m-%d");
        super::common::validate_strftime_format("ToDate", format).map_err(|error| {
            ParamValidationError::InvalidParameter {
                parameter: "format".to_string(),
                message: error.to_string(),
            }
        })
    }
}

/// ToDateTime transformation - convert value to datetime type
pub struct ToDateTimeTransformation;

impl TransformationDefinition for ToDateTimeTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ToDateTime".to_string(),
            category: TransformationCategory::DateTime,
            description: "Convert column to datetime type".to_string(),
            parameters: vec![ParameterDef {
                name: "format".to_string(),
                param_type: ParameterType::DateFormat,
                required: false,
                default_value: Some("%Y-%m-%d %H:%M:%S".to_string()),
                description: "Datetime format for parsing strings (optional)".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "2023-12-25 10:30:00".to_string(),
                params: std::collections::HashMap::new(),
                output: "2023-12-25 10:30:00".to_string(),
                description: Some("Convert to datetime type".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        let format = args
            .params
            .get("format")
            .map(|s| s.as_str())
            .unwrap_or("%Y-%m-%d %H:%M:%S");
        validate_strftime_format("ToDateTime", format)?;

        Ok(text_operand(&args.column, "ToDateTime")
            .str()
            .strip_chars(lit(NULL))
            .str()
            .to_datetime(
            Some(TimeUnit::Microseconds),
            None,
            strptime_options_with_format(format),
            lit("raise"),
        ))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_temporal_params(params, &["format"])?;
        let format = params
            .get("format")
            .map(String::as_str)
            .unwrap_or("%Y-%m-%d %H:%M:%S");
        super::common::validate_strftime_format("ToDateTime", format).map_err(|error| {
            ParamValidationError::InvalidParameter {
                parameter: "format".to_string(),
                message: error.to_string(),
            }
        })
    }
}
