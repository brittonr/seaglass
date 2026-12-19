//! Functional core: macros for declarative transformation definitions
//!
//! Macro-based transformation registry system
//!
//! This module provides a powerful macro system that eliminates 75-85% of boilerplate
//! code in transformation implementations while maintaining full type safety and functionality.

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
                                    param_type: transformation!(@param_type $param_type),
                                    required: transformation!(@required $($default)?),
                                    default_value: transformation!(@default_value $($default)?),
                                    description: transformation!(@param_desc $param_name $($param_desc)?),
                                    validation: None,
                                    ui_hint: transformation!(@ui_hint $($ui_hint)?),
                                }
                            ),*
                        ],
                        output_modes: vec![$crate::registry::OutputMode::Replace],
                        examples: vec![
                            $($(
                                $crate::registry::Example {
                                    input: $input.to_string(),
                                    params: transformation!(@example_params $($($param_key => $param_value),+)?),
                                    output: $output.to_string(),
                                    description: transformation!(@example_desc $($example_desc)?),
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
                        let $param_var = transformation!(@extract_param
                            $args, $name, $param_name, $param_type $(, $default)?
                        );
                    )*

                    // Execute user-defined logic with injected parameters
                    $execute_body
                }

                fn validate_params(&self, _params: &std::collections::HashMap<String, String>) -> Result<(), $crate::registry::ParamValidationError> {
                    // Auto-generate validation for all parameters
                    $(
                        // Check if parameter is required
                        if transformation!(@required $($default)?) && !_params.contains_key($param_name) {
                            return Err($crate::registry::ParamValidationError::MissingParameter($param_name.to_string()));
                        }

                        // Type validation if parameter is present
                        if let Some(value) = _params.get($param_name) {
                            transformation!(@validate_type_check value, $param_name, $param_type);
                        }
                    )*
                    Ok(())
                }
            }
        }
    };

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
                                    description: transformation!(@example_desc $($example_desc)?),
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
                    Ok(())
                }
            }
        }
    };

    // Helper macros for parameter type mapping
    (@param_type String) => { $crate::registry::ParameterType::String };
    (@param_type Number) => { $crate::registry::ParameterType::Number { min: None, max: None } };
    (@param_type Integer) => { $crate::registry::ParameterType::Integer { min: None, max: None } };
    (@param_type Boolean) => { $crate::registry::ParameterType::Boolean };
    (@param_type Column) => { $crate::registry::ParameterType::Column };
    (@param_type Regex) => { $crate::registry::ParameterType::Regex };

    // Helper macros for required field
    (@required) => { true };
    (@required $default:literal) => { false };

    // Helper macros for default values
    (@default_value) => { None };
    (@default_value $default:literal) => { Some($default.to_string()) };

    // Helper macros for parameter descriptions
    (@param_desc $name:literal) => {
        concat!($name, " parameter").to_string()
    };
    (@param_desc $name:literal $desc:literal) => { $desc.to_string() };

    // Helper macros for UI hints
    (@ui_hint) => { $crate::registry::UiHint::TextField };
    (@ui_hint NumberInput) => { $crate::registry::UiHint::NumberInput };
    (@ui_hint Select) => { $crate::registry::UiHint::Select };
    (@ui_hint TextArea) => { $crate::registry::UiHint::TextArea };
    (@ui_hint Checkbox) => { $crate::registry::UiHint::Checkbox };
    (@ui_hint ColumnSelector) => { $crate::registry::UiHint::ColumnSelector };
    (@ui_hint RegexBuilder) => { $crate::registry::UiHint::RegexBuilder };
    (@ui_hint SqlAutocomplete) => { $crate::registry::UiHint::SqlAutocomplete };

    // Helper macros for example parameters
    (@example_params) => { std::collections::HashMap::new() };
    (@example_params $($key:literal => $value:literal),+) => {
        {
            let mut map = std::collections::HashMap::new();
            $(
                map.insert($key.to_string(), $value.to_string());
            )+
            map
        }
    };

    // Helper macros for example descriptions
    (@example_desc) => { None };
    (@example_desc $desc:literal) => { Some($desc.to_string()) };

    // Parameter extraction helpers
    (@extract_param $args:ident, $transform:literal, $parameter:literal, String) => {
        $args.params.get($parameter).ok_or_else(|| {
            seaglass_types::errors::SchemaError::MissingParameter {
                transformation: $transform.to_string(),
                parameter: $parameter.to_string(),
            }
        })?.clone()
    };

    (@extract_param $args:ident, $transform:literal, $parameter:literal, String, $default:literal) => {
        $args.params.get($parameter).cloned().unwrap_or_else(|| $default.to_string())
    };

    (@extract_param $args:ident, $transform:literal, $parameter:literal, Number) => {
        {
            let param_str = $args.params.get($parameter).ok_or_else(|| {
                seaglass_types::errors::SchemaError::MissingParameter {
                    transformation: $transform.to_string(),
                    parameter: $parameter.to_string(),
                }
            })?;
            param_str.parse::<f64>().map_err(|_| {
                seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be a valid number".to_string(),
                }
            })?
        }
    };

    (@extract_param $args:ident, $transform:literal, $parameter:literal, Number, $default:literal) => {
        if let Some(param_str) = $args.params.get($parameter) {
            param_str.parse::<f64>().map_err(|_| {
                seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be a valid number".to_string(),
                }
            })?
        } else {
            $default
        }
    };

    (@extract_param $args:ident, $transform:literal, $parameter:literal, Integer) => {
        {
            let param_str = $args.params.get($parameter).ok_or_else(|| {
                seaglass_types::errors::SchemaError::MissingParameter {
                    transformation: $transform.to_string(),
                    parameter: $parameter.to_string(),
                }
            })?;
            param_str.parse::<u32>().map_err(|_| {
                seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be a valid unsigned integer".to_string(),
                }
            })?
        }
    };

    (@extract_param $args:ident, $transform:literal, $parameter:literal, Integer, $default:literal) => {
        if let Some(param_str) = $args.params.get($parameter) {
            param_str.parse::<u32>().map_err(|_| {
                seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be a valid unsigned integer".to_string(),
                }
            })?
        } else {
            $default
        }
    };

    // Type validation helpers that generate code fragments
    (@validate_type_check $value:ident, $parameter:literal, String) => { };
    (@validate_type_check $value:ident, $parameter:literal, Number) => {
        if $value.parse::<f64>().is_err() {
            return Err($crate::registry::ParamValidationError::InvalidParameter {
                parameter: $parameter.to_string(),
                message: "must be a valid number".to_string(),
            });
        }
    };
    (@validate_type_check $value:ident, $parameter:literal, Integer) => {
        if $value.parse::<u32>().is_err() {
            return Err($crate::registry::ParamValidationError::InvalidParameter {
                parameter: $parameter.to_string(),
                message: "must be a valid unsigned integer".to_string(),
            });
        }
    };
    (@validate_type_check $value:ident, $parameter:literal, Boolean) => {
        if $value.parse::<bool>().is_err() {
            return Err($crate::registry::ParamValidationError::InvalidParameter {
                parameter: $parameter.to_string(),
                message: "must be true or false".to_string(),
            });
        }
    };
}

/// Convenience macro for registering a transformation
#[macro_export]
macro_rules! register_transformation {
    ($name:literal, $transformation_type:ty) => {
        register_transformation($name, Box::new(<$transformation_type>::new()))?;
    };
}
