//! Functional core: shared utilities for datetime transformations
//!
//! This module provides shared functionality used across all datetime transformation modules.

// Re-export commonly used types for convenience
pub use crate::registry::{
    ComputationalComplexity, Example, ExecutionTimeCategory, MemoryHints, MemoryPressure,
    OutputMode, ParamValidationError, ParameterDef, ParameterType, PerformanceHints,
    RegistryColumnType, TransformationArgs, TransformationCategory, TransformationDefinition,
    TransformationMetadata, UiHint, ValidationRule,
};

// Re-export polars types commonly used in datetime transformations
pub use polars::prelude::{col, lit, DataType, Expr, StrptimeOptions, TimeUnit};

pub fn default_performance_hints() -> PerformanceHints {
    PerformanceHints {
        complexity: ComputationalComplexity::Linear,
        parallel_safe: true,
        cache_friendly: true,
        execution_time: ExecutionTimeCategory::Fast,
        io_bound: false,
    }
}

pub fn default_memory_hints() -> MemoryHints {
    MemoryHints {
        base_overhead_per_row: 8,
        temporary_overhead_factor: 1.0,
        streaming_friendly: true,
        memory_pressure: MemoryPressure::Low,
        cache_intermediate: false,
    }
}

pub fn default_strptime_options() -> StrptimeOptions {
    StrptimeOptions {
        format: None,
        strict: true,
        exact: true,
        cache: true,
    }
}

pub fn strptime_options_with_format(format: &str) -> StrptimeOptions {
    StrptimeOptions {
        format: Some(format.into()),
        ..default_strptime_options()
    }
}

/// Helper function to validate integer parameters
pub fn validate_integer_param(
    params: &std::collections::HashMap<String, String>,
    param_name: &str,
    required: bool,
) -> Result<(), ParamValidationError> {
    if required && !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }

    if let Some(value) = params.get(param_name) {
        if value.parse::<i32>().is_err() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: param_name.to_string(),
                message: "must be a valid integer".to_string(),
            });
        }
    }

    Ok(())
}

/// Helper function to validate enum parameters
pub fn validate_enum_param(
    params: &std::collections::HashMap<String, String>,
    param_name: &str,
    valid_options: &[&str],
    required: bool,
) -> Result<(), ParamValidationError> {
    if required && !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }

    if let Some(value) = params.get(param_name) {
        if !valid_options.contains(&value.as_str()) {
            return Err(ParamValidationError::InvalidParameter {
                parameter: param_name.to_string(),
                message: format!("must be one of: {}", valid_options.join(", ")),
            });
        }
    }

    Ok(())
}
