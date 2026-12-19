//! Compatibility form controls backed by Meteorite widgets.

use dioxus::prelude::*;

mod groups;
mod styles;

pub use groups::{FormGroup, FormGroupProps, FormLabel, FormLabelProps};

const DEFAULT_TEXTAREA_ROWS: u32 = 3;

/// Closed input scales mapped to Meteorite control sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSize {
    Small,
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct FormInputProps {
    /// The input value
    pub value: String,

    /// Value change handler
    pub onchange: EventHandler<String>,

    /// Input type
    #[props(default = "text".to_string())]
    pub r#type: String,

    /// Placeholder text
    #[props(default = String::new())]
    pub placeholder: String,

    /// Whether the input is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Whether the input is required
    #[props(default = false)]
    pub is_required: bool,

    /// Input visual scale
    #[props(default = InputSize::Medium)]
    pub scale: InputSize,

    /// Whether the input has an error
    #[props(default = false)]
    pub has_error: bool,

    /// Input ID
    pub id: Option<String>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn FormInput(props: FormInputProps) -> Element {
    let size = styles::input_size_to_meteorite(props.scale);
    let class = styles::form_input_classes(props.scale, props.has_error, &props.class);

    rsx! {
        met_widgets::form::FormInput {
            value: props.value,
            onchange: props.onchange,
            r#type: props.r#type,
            placeholder: props.placeholder,
            disabled: props.is_disabled,
            required: props.is_required,
            size,
            error: props.has_error,
            id: props.id,
            class,
            testid: props.testid,
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct FormSelectProps {
    /// The selected value
    pub value: String,

    /// Value change handler
    pub onchange: EventHandler<String>,

    /// The select options
    pub children: Element,

    /// Whether the select is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Whether the select is required
    #[props(default = false)]
    pub is_required: bool,

    /// Select visual scale
    #[props(default = InputSize::Medium)]
    pub scale: InputSize,

    /// Whether the select has an error
    #[props(default = false)]
    pub has_error: bool,

    /// Select ID
    pub id: Option<String>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn FormSelect(props: FormSelectProps) -> Element {
    let size = styles::input_size_to_meteorite(props.scale);
    let class = styles::form_select_classes(props.scale, props.has_error, &props.class);

    rsx! {
        met_widgets::form::FormSelect {
            value: props.value,
            onchange: props.onchange,
            disabled: props.is_disabled,
            required: props.is_required,
            size,
            error: props.has_error,
            id: props.id,
            class,
            testid: props.testid,
            {props.children}
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct FormTextareaProps {
    /// The textarea value
    pub value: String,

    /// Value change handler
    pub onchange: EventHandler<String>,

    /// Placeholder text
    #[props(default = String::new())]
    pub placeholder: String,

    /// Number of rows
    #[props(default = DEFAULT_TEXTAREA_ROWS)]
    pub rows: u32,

    /// Whether the textarea is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Whether the textarea is required
    #[props(default = false)]
    pub is_required: bool,

    /// Whether the textarea has an error
    #[props(default = false)]
    pub has_error: bool,

    /// Textarea ID
    pub id: Option<String>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn FormTextarea(props: FormTextareaProps) -> Element {
    let class = styles::form_textarea_classes(props.has_error, &props.class);

    rsx! {
        met_widgets::form::FormTextarea {
            value: props.value,
            onchange: props.onchange,
            placeholder: props.placeholder,
            rows: props.rows,
            disabled: props.is_disabled,
            required: props.is_required,
            error: props.has_error,
            id: props.id,
            class,
            testid: props.testid,
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct FormCheckboxProps {
    /// Whether the checkbox is checked
    pub is_checked: bool,

    /// Check change handler
    pub onchange: EventHandler<bool>,

    /// The label for the checkbox
    pub label: String,

    /// Whether the checkbox is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Checkbox ID
    pub id: Option<String>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn FormCheckbox(props: FormCheckboxProps) -> Element {
    let class = styles::form_checkbox_classes(&props.class);

    rsx! {
        met_widgets::form::FormCheckbox {
            checked: props.is_checked,
            onchange: props.onchange,
            label: props.label,
            disabled: props.is_disabled,
            id: props.id,
            class,
            testid: props.testid,
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct FormErrorProps {
    /// The error message
    pub message: String,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn FormError(props: FormErrorProps) -> Element {
    let class = styles::form_error_classes(&props.class);

    rsx! {
        met_widgets::form::FormError { message: props.message, class }
    }
}

