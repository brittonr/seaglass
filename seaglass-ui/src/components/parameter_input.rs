//! Parameter input component for transformation parameters
//!
//! This component specializes the crate::components::form_field::FormField for transformation parameter inputs,
//! providing integration with parameter definitions, column selection,
//! and transformation-specific validation.

use dioxus::prelude::*;

/// Parameter input validation error
#[derive(Clone, PartialEq, Debug)]
pub enum ParameterValidationError {
    Required,
    InvalidFormat,
    InvalidRange { min: String, max: String },
    InvalidColumn,
    Custom(String),
}

impl std::fmt::Display for ParameterValidationError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Display trait method cannot be declared const"
        )
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Required => write!(f, "This field is required"),
            Self::InvalidFormat => write!(f, "Invalid format"),
            Self::InvalidRange { min, max } => write!(f, "Value must be between {min} and {max}"),
            Self::InvalidColumn => write!(f, "Invalid column selection"),
            Self::Custom(msg) => write!(f, "{msg}"),
        }
    }
}

/// Properties for the ParameterInput component
#[derive(Props, Clone, PartialEq)]
pub struct ParameterInputProps {
    /// Parameter definition
    pub param_def: seaglass_registry_model::ParameterDef,
    /// Current parameter value
    pub value: String,
    /// Available column names for column selection
    #[props(default = vec![])]
    pub available_columns: Vec<String>,
    /// Whether to show advanced options
    #[props(default = false)]
    pub has_advanced_options: bool,
    /// Additional validation error
    #[props(optional)]
    pub validation_error: Option<String>,
    /// Visual scale of the form field
    #[props(default = crate::components::form_field::FormFieldSize::Medium)]
    pub scale: crate::components::form_field::FormFieldSize,
    /// Change handler
    pub on_change: EventHandler<String>,
    /// Validation handler
    #[props(optional)]
    pub on_validation: Option<EventHandler<Result<(), ParameterValidationError>>>,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn ParameterInput(props: ParameterInputProps) -> Element {
    debug_assert!(!props.param_def.name.is_empty());
    debug_assert!(props.available_columns.len() <= 1000); // Reasonable column limit

    let mut validation_state = use_signal(|| crate::components::form_field::ValidationState::None);

    let input_type = parameter_input_determine_type(&props.param_def, &props.available_columns);

    // Clone values for use in closure
    let param_def_for_validation = props.param_def.clone();
    let available_columns_for_validation = props.available_columns.clone();
    let on_validation = props.on_validation;
    let on_change = props.on_change;

    let handle_change = move |value: String| {
        let validation_result = parameter_input_validate_value(
            &value,
            &param_def_for_validation,
            &available_columns_for_validation,
        );
        let new_validation_state =
            parameter_input_create_validation_state(&validation_result, &value);

        validation_state.set(new_validation_state);

        if let Some(handler) = &on_validation {
            handler.call(validation_result);
        }

        on_change.call(value);
    };

    let help_text = parameter_input_build_help_text(&props.param_def);
    let final_validation_state = parameter_input_get_final_validation_state(
        validation_state(),
        props.validation_error.as_ref(),
    );

    rsx! {
        crate::components::form_field::FormField {
            label: props.param_def.name.clone(),
            input_type: input_type,
            value: props.value.clone(),
            placeholder: props.param_def.default_value.clone(),
            is_required: props.param_def.required,
            help_text: help_text,
            validation: final_validation_state,
            scale: props.scale,
            testid: props.testid,
            class: "parameter-input",
            on_change: handle_change,
        }
    }
}

/// Helper component for parameter input groups
#[component]
pub fn ParameterInputGroup(
    param_defs: Vec<seaglass_registry_model::ParameterDef>,
    current_values: std::collections::HashMap<String, String>,
    available_columns: Vec<String>,
    #[props(default = crate::components::form_field::FormFieldSize::Medium)]
    field_scale: crate::components::form_field::FormFieldSize,
    #[props(default = "Parameters".to_string())] title: String,
    #[props(default = false)] is_collapsible: bool,
    on_change: EventHandler<(String, String)>,
) -> Element {
    debug_assert!(!param_defs.is_empty());
    debug_assert!(param_defs.len() <= 100); // Reasonable parameter count
    debug_assert!(!title.is_empty());

    let mut expanded = use_signal(|| true);

    rsx! {
        div { class: "parameter-input-group",
            ParameterInputGroupHeader {
                title: title.clone(),
                is_collapsible: is_collapsible,
                is_expanded: expanded(),
                on_toggle: move |_| { expanded.set(!expanded()); }
            }

            if expanded() {
                ParameterInputGroupContent {
                    param_defs: param_defs.clone(),
                    current_values: current_values.clone(),
                    available_columns: available_columns.clone(),
                    field_scale: field_scale,
                    on_change: on_change
                }
            }
        }
    }
}

#[component]
fn ParameterInputGroupHeader(
    title: String,
    is_collapsible: bool,
    is_expanded: bool,
    on_toggle: EventHandler<()>,
) -> Element {
    debug_assert!(!title.is_empty());

    rsx! {
        div { class: "parameter-group-header",
            h3 { class: "parameter-group-title", "{title}" }
            if is_collapsible {
                button {
                    class: "parameter-group-toggle",
                    onclick: move |_| { on_toggle.call(()); },
                    if is_expanded { "−" } else { "+" }
                }
            }
        }
    }
}

#[component]
fn ParameterInputGroupContent(
    param_defs: Vec<seaglass_registry_model::ParameterDef>,
    current_values: std::collections::HashMap<String, String>,
    available_columns: Vec<String>,
    field_scale: crate::components::form_field::FormFieldSize,
    on_change: EventHandler<(String, String)>,
) -> Element {
    debug_assert!(!param_defs.is_empty());

    rsx! {
        div { class: "parameter-group-content",
            {param_defs.clone().into_iter().map(|param_def| {
                let param_name = param_def.name.clone();
                let param_name_for_closure = param_name.clone();
                let param_value = current_values.get(&param_name).cloned().unwrap_or_default();
                rsx! {
                    ParameterInput {
                        key: "{param_name}",
                        param_def: param_def.clone(),
                        value: param_value,
                        available_columns: available_columns.clone(),
                        scale: field_scale.clone(),
                        on_change: move |value| on_change.call((param_name_for_closure.clone(), value)),
                    }
                }
            })}
        }
    }
}

// Helper functions following Tiger Style functional core principle
fn parameter_input_validate_value(
    value: &str,
    param_def: &seaglass_registry_model::ParameterDef,
    available_columns: &[String],
) -> Result<(), ParameterValidationError> {
    debug_assert!(value.len() <= 10000); // Reasonable value length
    debug_assert!(available_columns.len() <= 1000);

    if param_def.required && value.is_empty() {
        return Err(ParameterValidationError::Required);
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
) -> ParameterValidationError {
    match error {
        met_widgets::ParameterValidationError::Required => ParameterValidationError::Required,
        met_widgets::ParameterValidationError::InvalidFormat => {
            ParameterValidationError::InvalidFormat
        }
        met_widgets::ParameterValidationError::BelowMinimum { min } => {
            ParameterValidationError::Custom(format!("Value must be at least {min}"))
        }
        met_widgets::ParameterValidationError::AboveMaximum { max } => {
            ParameterValidationError::Custom(format!("Value must be at most {max}"))
        }
        met_widgets::ParameterValidationError::InvalidColumn => {
            ParameterValidationError::InvalidColumn
        }
        met_widgets::ParameterValidationError::InvalidChoice { options } => {
            ParameterValidationError::Custom(format!("Must be one of: {}", options.join(", ")))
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
fn parameter_input_determine_type(
    param_def: &seaglass_registry_model::ParameterDef,
    available_columns: &[String],
) -> crate::components::form_field::InputType {
    debug_assert!(available_columns.len() <= 1000);

    match &param_def.param_type {
        seaglass_registry_model::ParameterType::String => {
            crate::components::form_field::InputType::Text
        }
        seaglass_registry_model::ParameterType::Integer { min, max } => {
            crate::components::form_field::InputType::Number {
                min: min.map(|v| v as f64),
                max: max.map(|v| v as f64),
                step: Some(1.0),
            }
        }
        seaglass_registry_model::ParameterType::Number { min, max } => {
            crate::components::form_field::InputType::Number {
                min: *min,
                max: *max,
                step: Some(0.1),
            }
        }
        seaglass_registry_model::ParameterType::Boolean => {
            crate::components::form_field::InputType::Select {
                options: vec![
                    crate::components::form_field::SelectOption::new(
                        "true".to_string(),
                        "Yes".to_string(),
                    ),
                    crate::components::form_field::SelectOption::new(
                        "false".to_string(),
                        "No".to_string(),
                    ),
                ],
            }
        }
        seaglass_registry_model::ParameterType::Column => {
            crate::components::form_field::InputType::Select {
                options: available_columns
                    .iter()
                    .map(|col| {
                        crate::components::form_field::SelectOption::new(col.clone(), col.clone())
                    })
                    .collect(),
            }
        }
        seaglass_registry_model::ParameterType::Enum { options } => {
            crate::components::form_field::InputType::Select {
                options: options
                    .iter()
                    .map(|opt| {
                        crate::components::form_field::SelectOption::new(opt.clone(), opt.clone())
                    })
                    .collect(),
            }
        }
        seaglass_registry_model::ParameterType::Regex => {
            crate::components::form_field::InputType::Text
        }
        seaglass_registry_model::ParameterType::DateFormat => {
            crate::components::form_field::InputType::Text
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
fn parameter_input_create_validation_state(
    validation_result: &Result<(), ParameterValidationError>,
    value: &str,
) -> crate::components::form_field::ValidationState {
    debug_assert!(value.len() <= 10000);

    match validation_result {
        Ok(()) => {
            if !value.is_empty() {
                crate::components::form_field::ValidationState::Valid
            } else {
                crate::components::form_field::ValidationState::None
            }
        }
        Err(error) => crate::components::form_field::ValidationState::Error(error.to_string()),
    }
}

fn parameter_input_build_help_text(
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

fn parameter_input_get_final_validation_state(
    current_state: crate::components::form_field::ValidationState,
    external_error: Option<&String>,
) -> crate::components::form_field::ValidationState {
    if let Some(error) = external_error {
        debug_assert!(!error.is_empty());
        crate::components::form_field::ValidationState::Error(error.clone())
    } else {
        current_state
    }
}

/// Helper function to create parameter inputs from parameter definitions
pub fn create_parameter_inputs(
    param_defs: &[seaglass_registry_model::ParameterDef],
    current_values: &std::collections::HashMap<String, String>,
    available_columns: &[String],
    field_scale: crate::components::form_field::FormFieldSize,
    on_change: impl Fn(String, String) + Copy + 'static,
) -> Vec<Element> {
    debug_assert!(!param_defs.is_empty());
    debug_assert!(param_defs.len() <= 100);
    debug_assert!(available_columns.len() <= 1000);

    param_defs
        .iter()
        .map(|param_def| {
            let param_name = param_def.name.clone();
            let param_name_for_key = param_name.clone();
            let param_name_for_closure = param_name.clone();
            let current_value = current_values.get(&param_name).cloned().unwrap_or_default();

            rsx! {
                ParameterInput {
                    key: "{param_name_for_key}",
                    param_def: param_def.clone(),
                    value: current_value,
                    available_columns: available_columns.to_vec(),
                    scale: field_scale.clone(),
                    on_change: move |value| on_change(param_name_for_closure.clone(), value),
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMETER_NAME: &str = "threshold";
    const COLUMN_NAME: &str = "amount";
    const VALID_INTEGER: &str = "5";
    const BELOW_INTEGER: &str = "-1";
    const INVALID_INTEGER: &str = "abc";
    const INTEGER_MINIMUM: i64 = 0;
    const INTEGER_MAXIMUM: i64 = 10;
    const MODE_FAST: &str = "fast";
    const MODE_ACCURATE: &str = "accurate";
    const MODE_MISSING: &str = "missing";
    const DESCRIPTION: &str = "Rows must meet threshold";
    const DEFAULT_VALUE: &str = "3";

    #[test]
    fn meteorite_definition_preserves_seaglass_parameter_facts() {
        let param = integer_param()
            .with_description(DESCRIPTION)
            .with_default(DEFAULT_VALUE);

        let definition = parameter_input_to_meteorite_definition(&param);

        assert_eq!(definition.name, PARAMETER_NAME);
        assert!(definition.required);
        assert_eq!(definition.description.as_deref(), Some(DESCRIPTION));
        assert_eq!(definition.default_value.as_deref(), Some(DEFAULT_VALUE));
    }

    #[test]
    fn delegated_validation_accepts_valid_integer() {
        let result = parameter_input_validate_value(VALID_INTEGER, &integer_param(), &[]);

        assert_eq!(result, Ok(()));
    }

    #[test]
    fn delegated_validation_rejects_invalid_integer() {
        let result = parameter_input_validate_value(INVALID_INTEGER, &integer_param(), &[]);

        assert_eq!(result, Err(ParameterValidationError::InvalidFormat));
    }

    #[test]
    fn delegated_validation_rejects_below_minimum_integer() {
        let result = parameter_input_validate_value(BELOW_INTEGER, &integer_param(), &[]);

        assert_eq!(
            result,
            Err(ParameterValidationError::Custom(
                "Value must be at least 0".to_string()
            ))
        );
    }

    #[test]
    fn delegated_validation_accepts_available_column() {
        let param = seaglass_registry_model::ParameterDef::required(
            PARAMETER_NAME,
            seaglass_registry_model::ParameterType::Column,
        );
        let columns = vec![COLUMN_NAME.to_string()];

        let result = parameter_input_validate_value(COLUMN_NAME, &param, &columns);

        assert_eq!(result, Ok(()));
    }

    #[test]
    fn delegated_validation_rejects_missing_column() {
        let param = seaglass_registry_model::ParameterDef::required(
            PARAMETER_NAME,
            seaglass_registry_model::ParameterType::Column,
        );
        let columns = vec![COLUMN_NAME.to_string()];

        let result = parameter_input_validate_value("other", &param, &columns);

        assert_eq!(result, Err(ParameterValidationError::InvalidColumn));
    }

    #[test]
    fn delegated_validation_accepts_enum_option() {
        let param = enum_param();

        let result = parameter_input_validate_value(MODE_FAST, &param, &[]);

        assert_eq!(result, Ok(()));
    }

    #[test]
    fn delegated_validation_rejects_unknown_enum_option() {
        let param = enum_param();

        let result = parameter_input_validate_value(MODE_MISSING, &param, &[]);

        assert_eq!(
            result,
            Err(ParameterValidationError::Custom(
                "Must be one of: fast, accurate".to_string()
            ))
        );
    }

    trait ParameterDefTestExt {
        fn with_description(self, description: &str) -> Self;
        fn with_default(self, default_value: &str) -> Self;
    }

    impl ParameterDefTestExt for seaglass_registry_model::ParameterDef {
        fn with_description(mut self, description: &str) -> Self {
            self.description = description.to_string();
            self
        }

        fn with_default(mut self, default_value: &str) -> Self {
            self.default_value = Some(default_value.to_string());
            self
        }
    }

    fn integer_param() -> seaglass_registry_model::ParameterDef {
        seaglass_registry_model::ParameterDef::required(
            PARAMETER_NAME,
            seaglass_registry_model::ParameterType::Integer {
                min: Some(INTEGER_MINIMUM),
                max: Some(INTEGER_MAXIMUM),
            },
        )
    }

    fn enum_param() -> seaglass_registry_model::ParameterDef {
        seaglass_registry_model::ParameterDef::required(
            PARAMETER_NAME,
            seaglass_registry_model::ParameterType::Enum {
                options: vec![MODE_FAST.to_string(), MODE_ACCURATE.to_string()],
            },
        )
    }
}
