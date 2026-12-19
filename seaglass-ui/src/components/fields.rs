//! Reusable form field components backed by Meteorite widgets.
//!
//! This module preserves Seaglass' compatibility types while delegating the
//! rendering shell to Rats/Meteorite.

use dioxus::prelude::*;

/// Input field types supported by the form system
/// Closed form control kinds; adding one requires an explicit widget mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, PartialEq)]
pub enum InputType {
    Text,
    Number {
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
    },
    Email,
    Password,
    TextArea {
        rows: Option<u32>,
    },
    Select {
        options: Vec<SelectOption>,
    },
    Checkbox,
}

/// Option for select inputs
#[derive(Clone, PartialEq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub disabled: Option<bool>,
}

impl SelectOption {

    pub fn disabled(mut self) -> Self {
        self.disabled = Some(true);
        self
    }
}

/// Form field validation state
/// Closed validation display states mapped to widget variants.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Debug, PartialEq)]
pub enum ValidationState {
    None,
    Valid,
    Warning(String),
    Error(String),
}

/// Size variants for form fields
/// Closed field scales mapped to Meteorite control sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Debug, PartialEq, Default)]
pub enum FormFieldSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct FormFieldProps {
    pub label: String,
    pub value: String,
    pub input_type: InputType,
    pub on_change: EventHandler<String>,

    #[props(default = ValidationState::None)]
    pub validation: ValidationState,

    #[props(default = false)]
    pub is_required: bool,

    #[props(default = false)]
    pub is_disabled: bool,

    #[props(default = FormFieldSize::Medium)]
    pub scale: FormFieldSize,

    #[props(default = None)]
    pub placeholder: Option<String>,

    #[props(default = None)]
    pub help_text: Option<String>,

    #[props(default = None)]
    pub on_enter: Option<EventHandler<()>>,

    #[props(default = String::new())]
    pub class: String,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn FormField(props: FormFieldProps) -> Element {
    debug_assert!(!props.label.is_empty());

    let field_id = use_signal(|| format!("field_{}", std::ptr::addr_of!(props) as usize));
    let input_type = input_type_to_meteorite(props.input_type.clone());
    let validation = validation_to_meteorite(props.validation.clone());
    let size = form_field_size_to_meteorite(&props.scale);
    let classes = form_field_legacy_class_names();
    let class = form_field_extra_class(&props.class);

    rsx! {
        met_widgets::form_field::FormField {
            label: props.label,
            value: props.value,
            input_type,
            on_change: props.on_change,
            validation,
            required: props.is_required,
            disabled: props.is_disabled,
            size,
            placeholder: props.placeholder,
            help_text: props.help_text,
            on_enter: props.on_enter,
            class,
            field_id: Some(field_id()),
            testid: props.testid,
            classes,
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "select conversion moves and collects owned options through non-const iterator APIs"
    )
)]
fn input_type_to_meteorite(input_type: InputType) -> met_widgets::form_field::InputType {
    match input_type {
        InputType::Text => met_widgets::form_field::InputType::Text,
        InputType::Number { min, max, step } => {
            met_widgets::form_field::InputType::Number { min, max, step }
        }
        InputType::Email => met_widgets::form_field::InputType::Email,
        InputType::Password => met_widgets::form_field::InputType::Password,
        InputType::TextArea { rows } => met_widgets::form_field::InputType::TextArea { rows },
        InputType::Select { options } => met_widgets::form_field::InputType::Select {
            options: options
                .into_iter()
                .map(select_option_to_meteorite)
                .collect(),
        },
        InputType::Checkbox => met_widgets::form_field::InputType::Checkbox,
    }
}

fn select_option_to_meteorite(option: SelectOption) -> met_widgets::form_field::SelectOption {
    met_widgets::form_field::SelectOption {
        value: option.value,
        label: option.label,
        disabled: option.disabled.unwrap_or(false),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "owned validation messages have destructors that stable const evaluation cannot run"
    )
)]
fn validation_to_meteorite(
    validation: ValidationState,
) -> met_widgets::form_field::ValidationState {
    match validation {
        ValidationState::None => met_widgets::form_field::ValidationState::None,
        ValidationState::Valid => met_widgets::form_field::ValidationState::Valid,
        ValidationState::Warning(message) => {
            met_widgets::form_field::ValidationState::Warning(message)
        }
        ValidationState::Error(message) => met_widgets::form_field::ValidationState::Error(message),
    }
}

const fn form_field_size_to_meteorite(size: &FormFieldSize) -> met_core::Size {
    match size {
        FormFieldSize::Small => met_core::Size::Sm,
        FormFieldSize::Medium => met_core::Size::Md,
        FormFieldSize::Large => met_core::Size::Lg,
    }
}

fn form_field_extra_class(extra_class: &str) -> String {
    join_classes(&[extra_class])
}

fn form_field_legacy_class_names() -> met_widgets::form_field::FormFieldClasses {
    met_widgets::form_field::FormFieldClasses {
        field: "form-field".to_string(),
        label: "form-label".to_string(),
        required: "required-indicator".to_string(),
        help_icon: "help-icon".to_string(),
        input: "form-input".to_string(),
        error_state: "has-error".to_string(),
        warning_state: "has-warning".to_string(),
        success_state: "has-success".to_string(),
        disabled: "disabled".to_string(),
        error_message: "form-error-message".to_string(),
        warning_message: "form-warning-message".to_string(),
        success_message: "form-success-message".to_string(),
        help_text: "form-help-text".to_string(),
    }
}

fn join_classes(classes: &[&str]) -> String {
    classes
        .iter()
        .copied()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUE: &str = "value";
    const LABEL: &str = "Value";
    const EXTRA_CLASS: &str = "custom-field";

    #[test]
    fn select_option_mapping_preserves_disabled_default() {
        let option = SelectOption {
            value: VALUE.to_string(),
            label: LABEL.to_string(),
            disabled: None,
        };
        let mapped = select_option_to_meteorite(option);

        assert_eq!(mapped.value, VALUE);
        assert_eq!(mapped.label, LABEL);
        assert!(!mapped.disabled);
    }

    #[test]
    fn select_option_mapping_preserves_disabled_state() {
        let option = SelectOption {
            value: VALUE.to_string(),
            label: LABEL.to_string(),
            disabled: None,
        }
        .disabled();
        let mapped = select_option_to_meteorite(option);

        assert!(mapped.disabled);
    }

    #[test]
    fn validation_mapping_preserves_warning_message() {
        let validation = validation_to_meteorite(ValidationState::Warning("careful".to_string()));

        assert_eq!(
            validation,
            met_widgets::form_field::ValidationState::Warning("careful".to_string())
        );
    }

    #[test]
    fn size_mapping_preserves_large_size() {
        let size = form_field_size_to_meteorite(&FormFieldSize::Large);

        assert_eq!(size, met_core::Size::Lg);
    }

    #[test]
    fn extra_classes_pass_through_extra_class() {
        let class = form_field_extra_class(EXTRA_CLASS);

        assert_eq!(class, "custom-field");
    }

    #[test]
    fn extra_classes_omit_empty_extra_class() {
        let class = form_field_extra_class("");

        assert_eq!(class, "");
    }
}
