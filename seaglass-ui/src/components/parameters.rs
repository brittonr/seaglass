//! Parameter input component for transformation parameters
//!
//! This component specializes [`super::fields::FormField`] for transformation parameter inputs,
//! providing integration with parameter definitions, column selection,
//! and transformation-specific validation.

use dioxus::prelude::*;

mod validation;

/// Parameter input validation error
/// Closed built-in failure kinds; `Custom` carries extensible domain-specific errors.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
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
    #[props(default = super::fields::FormFieldSize::Medium)]
    pub scale: super::fields::FormFieldSize,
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

    let mut validation_state = use_signal(|| super::fields::ValidationState::None);

    let input_type =
        validation::parameter_input_determine_type(&props.param_def, &props.available_columns);

    // Clone values for use in closure
    let param_def_for_validation = props.param_def.clone();
    let available_columns_for_validation = props.available_columns.clone();
    let on_validation = props.on_validation;
    let on_change = props.on_change;

    let handle_change = move |value: String| {
        let validation_result = validation::parameter_input_validate_value(
            &value,
            &param_def_for_validation,
            &available_columns_for_validation,
        );
        let new_validation_state =
            validation::state_from_result(&validation_result, &value);

        validation_state.set(new_validation_state);

        if let Some(handler) = &on_validation {
            handler.call(validation_result);
        }

        on_change.call(value);
    };

    let help_text = validation::parameter_input_build_help_text(&props.param_def);
    let final_validation_state = validation::parameter_input_get_final_validation_state(
        validation_state(),
        props.validation_error.as_ref(),
    );

    rsx! {
        super::fields::FormField {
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
    #[props(default = super::fields::FormFieldSize::Medium)]
    field_scale: super::fields::FormFieldSize,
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
    field_scale: super::fields::FormFieldSize,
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


