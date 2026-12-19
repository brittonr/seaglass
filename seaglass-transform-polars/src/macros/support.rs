#[doc(hidden)]
#[macro_export]
macro_rules! transformation_support {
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
            let parsed = param_str.parse::<f64>().map_err(|_| {
                seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be a valid number".to_string(),
                }
            })?;
            // `NaN`, `inf`, and an overflowing literal (`1e400`) parse but poison every value.
            if !parsed.is_finite() {
                return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be finite".to_string(),
                });
            }
            parsed
        }
    };

    (@extract_param $args:ident, $transform:literal, $parameter:literal, Number, $default:literal) => {
        if let Some(param_str) = $args.params.get($parameter) {
            let parsed = param_str.parse::<f64>().map_err(|_| {
                seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be a valid number".to_string(),
                }
            })?;
            if !parsed.is_finite() {
                return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
                    parameter: $parameter.to_string(),
                    value: param_str.clone(),
                    reason: "must be finite".to_string(),
                });
            }
            parsed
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
        match $value.parse::<f64>() {
            Ok(parsed) if parsed.is_finite() => {}
            Ok(_) => {
                return Err($crate::registry::ParamValidationError::InvalidParameter {
                    parameter: $parameter.to_string(),
                    message: "must be finite".to_string(),
                });
            }
            Err(_) => {
                return Err($crate::registry::ParamValidationError::InvalidParameter {
                    parameter: $parameter.to_string(),
                    message: "must be a valid number".to_string(),
                });
            }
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
