//! Functional core: macros for declarative transformation definitions
//!
//! Macro-based transformation registry system
//!
//! This module provides a powerful macro system that eliminates 75-85% of boilerplate
//! code in transformation implementations while maintaining full type safety and functionality.

include!("macros/support.rs");

/// Main macro for defining transformations with minimal boilerplate
///
/// # Usage
///
/// ```rust,ignore
/// transformation! {
///     "Round", Numeric, "Round numbers to specified decimal places",
///     params: [
///         "decimals": Integer = 2, hint: NumberInput, desc: "Number of decimal places"
///     ],
///     execute: |args, decimals| {
///         let factor = 10_f64.powi(decimals as i32);
///         Ok(col(&args.column).cast(DataType::Float64)
///             .map(move |s| {
///                 let ca = s.f64()?;
///                 let result = ca.apply_values(move |x| (x * factor).round() / factor);
///                 Ok(result.into_column())
///             }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
///     },
///     examples: [
///         "3.14159", {"decimals": "2"} => "3.14", "Round to 2 decimal places"
///     ]
/// }
/// ```
#[macro_export]
macro_rules! transformation {
    // No parameters version - simpler syntax
    (
        $name:literal,
        $category:ident,
        $description:literal,

        params: [],

        execute: |$args:ident| $execute_body:expr

        $(,
        examples: [
            $(
                input: $input:literal => output: $output:literal
                $(, desc: $example_desc:literal)?
            ),*
        ])?
    ) => {
        paste::paste! {
            pub struct [<$name Transformation>];

            impl $crate::registry::TransformationDefinition for [<$name Transformation>] {
                fn metadata(&self) -> $crate::registry::TransformationMetadata {
                    $crate::registry::TransformationMetadata {
                        name: $name.to_string(),
                        category: $crate::registry::TransformationCategory::$category,
                        description: $description.to_string(),
                        parameters: vec![],
                        output_modes: vec![$crate::registry::OutputMode::Replace],
                        examples: vec![
                            $($(
                                $crate::registry::Example {
                                    input: $input.to_string(),
                                    params: std::collections::HashMap::new(),
                                    output: $output.to_string(),
                                    description: transformation_support!(@example_desc $($example_desc)?),
                                }
                            ),*)?
                        ],
                        validation_rules: vec![],
                        performance_hints: $crate::registry::PerformanceHints {
                            complexity: $crate::registry::ComputationalComplexity::Linear,
                            parallel_safe: true,
                            cache_friendly: true,
                            execution_time: $crate::registry::ExecutionTimeCategory::Fast,
                            io_bound: false,
                        },
                        memory_hints: $crate::registry::MemoryHints {
                            base_overhead_per_row: 8,
                            temporary_overhead_factor: 1.0,
                            streaming_friendly: true,
                            memory_pressure: $crate::registry::MemoryPressure::Low,
                            cache_intermediate: false,
                        },
                    }
                }

                fn execute(&self, $args: &$crate::registry::TransformationArgs) -> Result<polars::prelude::Expr, seaglass_types::errors::SchemaError> {
                    $execute_body
                }

                fn validate_params(&self, _params: &std::collections::HashMap<String, String>) -> Result<(), $crate::registry::ParamValidationError> {
                    $crate::parameters::validate_no_params(_params)
                }
            }
        }
    };

    (
        $name:literal,
        $category:ident,
        $description:literal,

        // Parameters with automatic validation generation
        params: [
            $(
                $param_name:literal: $param_type:ident
                $(= $default:literal)?
                $(, hint: $ui_hint:ident)?
                $(, desc: $param_desc:literal)?
            ),*
        ],

        // Execution logic with parameter injection
        execute: |$args:ident $(, $param_var:ident)*| $execute_body:expr

        $(,
        // Optional examples
        examples: [
            $(
                input: $input:literal
                $(, params: {$($param_key:literal: $param_value:literal),+})?
                => output: $output:literal
                $(, desc: $example_desc:literal)?
            ),*
        ])?
    ) => {
        paste::paste! {
            pub struct [<$name Transformation>];

            impl $crate::registry::TransformationDefinition for [<$name Transformation>] {
                fn metadata(&self) -> $crate::registry::TransformationMetadata {
                    $crate::registry::TransformationMetadata {
                        name: $name.to_string(),
                        category: $crate::registry::TransformationCategory::$category,
                        description: $description.to_string(),
                        parameters: vec![
                            $(
                                $crate::registry::ParameterDef {
                                    name: $param_name.to_string(),
                                    param_type: transformation_support!(@param_type $param_type),
                                    required: transformation_support!(@required $($default)?),
                                    default_value: transformation_support!(@default_value $($default)?),
                                    description: transformation_support!(@param_desc $param_name $($param_desc)?),
                                    validation: None,
                                    ui_hint: transformation_support!(@ui_hint $($ui_hint)?),
                                }
                            ),*
                        ],
                        output_modes: vec![$crate::registry::OutputMode::Replace],
                        examples: vec![
                            $($(
                                $crate::registry::Example {
                                    input: $input.to_string(),
                                    params: transformation_support!(@example_params $($($param_key => $param_value),+)?),
                                    output: $output.to_string(),
                                    description: transformation_support!(@example_desc $($example_desc)?),
                                }
                            ),*)?
                        ],
                        validation_rules: vec![],
                        performance_hints: $crate::registry::PerformanceHints {
                            complexity: $crate::registry::ComputationalComplexity::Linear,
                            parallel_safe: true,
                            cache_friendly: true,
                            execution_time: $crate::registry::ExecutionTimeCategory::Fast,
                            io_bound: false,
                        },
                        memory_hints: $crate::registry::MemoryHints {
                            base_overhead_per_row: 8,
                            temporary_overhead_factor: 1.0,
                            streaming_friendly: true,
                            memory_pressure: $crate::registry::MemoryPressure::Low,
                            cache_intermediate: false,
                        },
                    }
                }

                fn execute(&self, $args: &$crate::registry::TransformationArgs) -> Result<polars::prelude::Expr, seaglass_types::errors::SchemaError> {
                    // Auto-generate parameter extraction
                    $(
                        let $param_var = transformation_support!(@extract_param
                            $args, $name, $param_name, $param_type $(, $default)?
                        );
                    )*

                    // Execute user-defined logic with injected parameters
                    $execute_body
                }

                fn validate_params(&self, _params: &std::collections::HashMap<String, String>) -> Result<(), $crate::registry::ParamValidationError> {
                    // Reject keys the transformation does not declare; execute only reads the
                    // declared names, so an extra key was silently ignored.
                    let allowed = [$($param_name),*];
                    for key in _params.keys() {
                        if !allowed.contains(&key.as_str()) {
                            return Err($crate::registry::ParamValidationError::InvalidParameter {
                                parameter: key.clone(),
                                message: "unknown parameter".to_string(),
                            });
                        }
                    }
                    // Auto-generate validation for all parameters
                    $(
                        // Check if parameter is required
                        if transformation_support!(@required $($default)?) && !_params.contains_key($param_name) {
                            return Err($crate::registry::ParamValidationError::MissingParameter($param_name.to_string()));
                        }

                        // Type validation if parameter is present
                        if let Some(value) = _params.get($param_name) {
                            transformation_support!(@validate_type_check value, $param_name, $param_type);
                        }
                    )*
                    Ok(())
                }
            }
        }
    };

    // Helper macros for parameter type mapping
}

/// Convenience macro for registering a transformation
#[macro_export]
macro_rules! register_transformation {
    ($name:literal, $transformation_type:ty) => {
        register_transformation($name, Box::new(<$transformation_type>::new()))?;
    };
}
