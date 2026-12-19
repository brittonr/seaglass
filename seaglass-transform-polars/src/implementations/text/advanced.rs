//! Functional core: advanced string transformations (regex, text processing)

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

fn regex_cache_error(error: &regex::Error) -> PolarsError {
    PolarsError::ComputeError(
        format!("failed to compile cached string operation regex: {error}").into(),
    )
}

/// RemoveNonAlphanumeric transformation - removes all non-alphanumeric characters
pub struct RemoveNonAlphanumericTransformation;

impl TransformationDefinition for RemoveNonAlphanumericTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "RemoveNonAlphanumeric".to_string(),
            category: TransformationCategory::String,
            description: "Remove all non-alphanumeric characters from text".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "Hello, World! 123",
                    output: "HelloWorld123",
                    description: "Remove punctuation and special characters",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Use map for proper regex replacement with null handling
        Ok(crate::implementations::text::common::text_source(&args.column).map(
            |s| {
                let chunked_array = s.str()?;
                // Use cached regex to remove all non-alphanumeric characters.
                let regex =
                    super::common::regex_cache::non_alphanumeric().map_err(regex_cache_error)?;

                let result = chunked_array.apply(|v| {
                    v.map(|text| std::borrow::Cow::Owned(regex.replace_all(text, "").to_string()))
                });
                Ok(result.into_column())
            },
            |_, _| Ok(Field::new("".into(), DataType::String)),
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// NormalizeWhitespace transformation - normalizes all whitespace to single spaces
pub struct NormalizeWhitespaceTransformation;

impl TransformationDefinition for NormalizeWhitespaceTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "NormalizeWhitespace".to_string(),
            category: TransformationCategory::String,
            description: "Replace all whitespace sequences with single spaces and trim".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "  Hello   World  ",
                    output: "Hello World",
                    description: "Normalize whitespace and trim",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Use custom function for proper whitespace normalization with regex
        Ok(crate::implementations::text::common::text_source(&args.column).map(
            |s| {
                let chunked_array = s.str()?;
                // Use cached regex to replace all whitespace sequences with one space.
                let regex = super::common::regex_cache::whitespace_normalize()
                    .map_err(regex_cache_error)?;

                let result = chunked_array.apply(|v| {
                    v.map(|text| {
                        std::borrow::Cow::Owned(regex.replace_all(text.trim(), " ").to_string())
                    })
                });
                Ok(result.into_column())
            },
            |_, _| Ok(Field::new("".into(), DataType::String)),
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}
