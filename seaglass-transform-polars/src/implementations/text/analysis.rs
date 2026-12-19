//! Functional core: string analysis transformations (length, contains)

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Length transformation - calculates the length of text
pub struct LengthTransformation;

impl TransformationDefinition for LengthTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Length".to_string(),
            category: TransformationCategory::String,
            description: "Calculate the length of text in characters".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "Hello World",
                    output: "11",
                    description: "Get length of text",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(crate::implementations::text::common::text_source(&args.column).str().len_chars())
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// Contains transformation - checks if text contains a substring
pub struct ContainsTransformation;

impl TransformationDefinition for ContainsTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Contains".to_string(),
            category: TransformationCategory::String,
            description: "Check if text contains a substring".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_SUBSTRING.to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "Substring to search for".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "Hello World",
                    output: "true",
                    params: vec![("substring", "World")],
                    description: "Check if text contains 'World'",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let substring = args
            .params
            .get(super::common::PARAM_SUBSTRING)
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "Contains".to_string(),
                parameter: super::common::PARAM_SUBSTRING.to_string(),
            })?;

        // The needle is text, not a pattern: `.` and `+` match themselves.
        Ok(crate::implementations::text::common::text_source(&args.column)
            .str()
            .contains_literal(lit(substring.as_str())))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_text_params(params, &[super::common::PARAM_SUBSTRING])?;
        // Check required parameters
        if !params.contains_key(super::common::PARAM_SUBSTRING) {
            return Err(ParamValidationError::MissingParameter(
                super::common::PARAM_SUBSTRING.to_string(),
            ));
        }
        Ok(())
    }
}

/// StartsWith transformation - checks if text starts with a prefix
pub struct StartsWithTransformation;

impl TransformationDefinition for StartsWithTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "StartsWith".to_string(),
            category: TransformationCategory::String,
            description: "Check if text starts with a prefix".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_PREFIX.to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "Prefix to check for".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "Hello World",
                    output: "true",
                    params: vec![("prefix", "Hello")],
                    description: "Check if text starts with 'Hello'",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let prefix = args
            .params
            .get(super::common::PARAM_PREFIX)
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "StartsWith".to_string(),
                parameter: super::common::PARAM_PREFIX.to_string(),
            })?;

        Ok(crate::implementations::text::common::text_source(&args.column).str().starts_with(lit(prefix.as_str())))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_text_params(params, &[super::common::PARAM_PREFIX])?;
        // Check required parameters
        if !params.contains_key(super::common::PARAM_PREFIX) {
            return Err(ParamValidationError::MissingParameter(
                super::common::PARAM_PREFIX.to_string(),
            ));
        }
        Ok(())
    }
}

/// EndsWith transformation - checks if text ends with a suffix
pub struct EndsWithTransformation;

impl TransformationDefinition for EndsWithTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "EndsWith".to_string(),
            category: TransformationCategory::String,
            description: "Check if text ends with a suffix".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_SUFFIX.to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "Suffix to check for".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "Hello World",
                    output: "true",
                    params: vec![("suffix", "World")],
                    description: "Check if text ends with 'World'",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let suffix = args
            .params
            .get(super::common::PARAM_SUFFIX)
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "EndsWith".to_string(),
                parameter: super::common::PARAM_SUFFIX.to_string(),
            })?;

        Ok(crate::implementations::text::common::text_source(&args.column).str().ends_with(lit(suffix.as_str())))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_text_params(params, &[super::common::PARAM_SUFFIX])?;
        // Check required parameters
        if !params.contains_key(super::common::PARAM_SUFFIX) {
            return Err(ParamValidationError::MissingParameter(
                super::common::PARAM_SUFFIX.to_string(),
            ));
        }
        Ok(())
    }
}
