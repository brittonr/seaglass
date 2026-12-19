//! Conversion and validation shared by parameter input widgets.

// Helper functions following Tiger Style functional core principle
pub(super) fn parameter_input_validate_value(
    value: &str,
    param_def: &seaglass_registry_model::ParameterDef,
    available_columns: &[String],
) -> Result<(), super::ParameterValidationError> {
    debug_assert!(value.len() <= 10000); // Reasonable value length
    debug_assert!(available_columns.len() <= 1000);

    if param_def.required && value.is_empty() {
        return Err(super::ParameterValidationError::Required);
    }

    if value.is_empty() && !param_def.required {
        return Ok(());
    }

    let definition = parameter_input_to_meteorite_definition(param_def);
    met_widgets::validate_parameter_value(value, &definition, available_columns)
        .map_err(parameter_input_from_meteorite_error)
}

fn parameter_input_to_meteorite_definition(
    param_def: &seaglass_registry_model::ParameterDef,
) -> met_widgets::ParameterDefinition {
    let mut definition = met_widgets::ParameterDefinition::new(
        param_def.name.clone(),
        parameter_input_to_meteorite_kind(&param_def.param_type),
    );
    if param_def.required {
        definition = definition.required();
    }
    if !param_def.description.is_empty() {
        definition = definition.description(param_def.description.clone());
    }
    if let Some(default_value) = &param_def.default_value {
        definition = definition.default_value(default_value.clone());
    }
    definition
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "enum parameter conversion clones owned option lists through non-const APIs"
    )
)]
fn parameter_input_to_meteorite_kind(
    param_type: &seaglass_registry_model::ParameterType,
) -> met_widgets::ParameterKind {
    match param_type {
        seaglass_registry_model::ParameterType::String => met_widgets::ParameterKind::Text,
        seaglass_registry_model::ParameterType::Integer { min, max } => {
            met_widgets::ParameterKind::Integer {
                min: *min,
                max: *max,
            }
        }
        seaglass_registry_model::ParameterType::Number { min, max } => {
            met_widgets::ParameterKind::Number {
                min: *min,
                max: *max,
            }
        }
        seaglass_registry_model::ParameterType::Boolean => met_widgets::ParameterKind::Boolean,
        seaglass_registry_model::ParameterType::Column => met_widgets::ParameterKind::Column,
        seaglass_registry_model::ParameterType::Enum { options } => {
            met_widgets::ParameterKind::Choice {
                options: options.clone(),
            }
        }
        seaglass_registry_model::ParameterType::Regex => met_widgets::ParameterKind::Regex,
        seaglass_registry_model::ParameterType::DateFormat => {
            met_widgets::ParameterKind::DateFormat
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "validation error conversion formats owned diagnostic text at runtime"
    )
)]
fn parameter_input_from_meteorite_error(
    error: met_widgets::ParameterValidationError,
) -> super::ParameterValidationError {
    match error {
        met_widgets::ParameterValidationError::Required => super::ParameterValidationError::Required,
        met_widgets::ParameterValidationError::InvalidFormat => {
            super::ParameterValidationError::InvalidFormat
        }
        met_widgets::ParameterValidationError::BelowMinimum { min } => {
            super::ParameterValidationError::Custom(format!("Value must be at least {min}"))
        }
        met_widgets::ParameterValidationError::AboveMaximum { max } => {
            super::ParameterValidationError::Custom(format!("Value must be at most {max}"))
        }
        met_widgets::ParameterValidationError::InvalidColumn => {
            super::ParameterValidationError::InvalidColumn
        }
        met_widgets::ParameterValidationError::InvalidChoice { options } => {
            super::ParameterValidationError::Custom(format!("Must be one of: {}", options.join(", ")))
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "input type selection allocates and collects owned options through non-const APIs"
    )
)]
pub(super) fn parameter_input_determine_type(
    param_def: &seaglass_registry_model::ParameterDef,
    available_columns: &[String],
) -> super::super::fields::InputType {
    debug_assert!(available_columns.len() <= 1000);

    match &param_def.param_type {
        seaglass_registry_model::ParameterType::String => {
            super::super::fields::InputType::Text
        }
        seaglass_registry_model::ParameterType::Integer { min, max } => {
            super::super::fields::InputType::Number {
                min: min.map(|v| v as f64),
                max: max.map(|v| v as f64),
                step: Some(1.0),
            }
        }
        seaglass_registry_model::ParameterType::Number { min, max } => {
            super::super::fields::InputType::Number {
                min: *min,
                max: *max,
                step: Some(0.1),
            }
        }
        seaglass_registry_model::ParameterType::Boolean => {
            super::super::fields::InputType::Select {
                options: vec![
                    super::super::fields::SelectOption {
                        value: "true".to_string(),
                        label: "Yes".to_string(),
                        disabled: None,
                    },
                    super::super::fields::SelectOption {
                        value: "false".to_string(),
                        label: "No".to_string(),
                        disabled: None,
                    },
                ],
            }
        }
        seaglass_registry_model::ParameterType::Column => {
            super::super::fields::InputType::Select {
                options: available_columns
                    .iter()
                    .map(|col| super::super::fields::SelectOption {
                        value: col.clone(),
                        label: col.clone(),
                        disabled: None,
                    })
                    .collect(),
            }
        }
        seaglass_registry_model::ParameterType::Enum { options } => {
            super::super::fields::InputType::Select {
                options: options
                    .iter()
                    .map(|opt| super::super::fields::SelectOption {
                        value: opt.clone(),
                        label: opt.clone(),
                        disabled: None,
                    })
                    .collect(),
            }
        }
        seaglass_registry_model::ParameterType::Regex => {
            super::super::fields::InputType::Text
        }
        seaglass_registry_model::ParameterType::DateFormat => {
            super::super::fields::InputType::Text
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "validation state conversion formats owned error text through Display"
    )
)]
pub(super) fn state_from_result(
    validation_result: &Result<(), super::ParameterValidationError>,
    value: &str,
) -> super::super::fields::ValidationState {
    debug_assert!(value.len() <= 10000);

    match validation_result {
        Ok(()) => {
            if !value.is_empty() {
                super::super::fields::ValidationState::Valid
            } else {
                super::super::fields::ValidationState::None
            }
        }
        Err(error) => super::super::fields::ValidationState::Error(error.to_string()),
    }
}

pub(super) fn parameter_input_build_help_text(
    param_def: &seaglass_registry_model::ParameterDef,
) -> Option<String> {
    debug_assert!(!param_def.name.is_empty());

    let mut help_parts = Vec::new();

    if !param_def.description.is_empty() {
        help_parts.push(param_def.description.clone());
    }

    if let Some(default) = &param_def.default_value {
        help_parts.push(format!("Default: {default}"));
    }

    if help_parts.is_empty() {
        None
    } else {
        Some(help_parts.join(" • "))
    }
}

pub(super) fn parameter_input_get_final_validation_state(
    current_state: super::super::fields::ValidationState,
    external_error: Option<&String>,
) -> super::super::fields::ValidationState {
    if let Some(error) = external_error {
        debug_assert!(!error.is_empty());
        super::super::fields::ValidationState::Error(error.clone())
    } else {
        current_state
    }
}

#[cfg(test)]
mod tests;
