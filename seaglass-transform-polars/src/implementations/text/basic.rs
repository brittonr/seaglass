//! Functional core: basic string transformations (case, trimming)

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Capitalize transformation - converts text to uppercase (legacy naming)
pub struct CapitalizeTransformation;

impl TransformationDefinition for CapitalizeTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Capitalize".to_string(),
            category: TransformationCategory::String,
            description: "Convert text to uppercase".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "hello world",
                    output: "HELLO WORLD",
                    description: "Convert to uppercase",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // For now, implementing as uppercase (as in the original)
        Ok(crate::implementations::text::common::text_source(&args.column).str().to_uppercase())
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Use the ParameterValidator trait method for no-parameter transformations
        crate::parameters::validate_no_params(params)
    }
}

/// UpperCase transformation - converts text to uppercase
pub struct UpperCaseTransformation;

impl TransformationDefinition for UpperCaseTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "UpperCase".to_string(),
            category: TransformationCategory::String,
            description: "Convert text to uppercase".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "Hello World",
                    output: "HELLO WORLD",
                    description: "Convert to uppercase",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(crate::implementations::text::common::text_source(&args.column).str().to_uppercase())
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Use the ParameterValidator trait method for no-parameter transformations
        crate::parameters::validate_no_params(params)
    }
}

/// LowerCase transformation - converts text to lowercase
pub struct LowerCaseTransformation;

impl TransformationDefinition for LowerCaseTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "LowerCase".to_string(),
            category: TransformationCategory::String,
            description: "Convert text to lowercase".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "Hello World",
                    output: "hello world",
                    description: "Convert to lowercase",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(crate::implementations::text::common::text_source(&args.column).str().to_lowercase())
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Use the ParameterValidator trait method for no-parameter transformations
        crate::parameters::validate_no_params(params)
    }
}

/// Trim transformation - removes leading and trailing whitespace
pub struct TrimTransformation;

impl TransformationDefinition for TrimTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Trim".to_string(),
            category: TransformationCategory::String,
            description: "Remove leading and trailing whitespace from text".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_example(
                super::common::SimpleStringExample {
                    input: "  hello world  ",
                    output: "hello world",
                    description: "Remove surrounding whitespace",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // A null match set trims Unicode whitespace (`str::trim`), not just spaces.
        Ok(crate::implementations::text::common::text_source(&args.column).str().strip_chars(lit(NULL)))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Use the ParameterValidator trait method for no-parameter transformations
        crate::parameters::validate_no_params(params)
    }
}
