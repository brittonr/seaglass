//! Compatibility form controls backed by Meteorite widgets.

use dioxus::prelude::*;

const DEFAULT_TEXTAREA_ROWS: u32 = 3;

#[derive(Props, Clone, PartialEq)]
pub struct FormGroupProps {
    /// The form control content
    pub children: Element,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn FormGroup(props: FormGroupProps) -> Element {
    let class = form_group_classes(&props.class);

    rsx! {
        met_widgets::form::FormGroup { class, testid: props.testid, {props.children} }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct FormLabelProps {
    /// The label text
    pub text: String,

    /// Whether the field is required
    #[props(default = false)]
    pub is_required: bool,

    /// The ID of the form control this label is for
    pub r#for: Option<String>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn FormLabel(props: FormLabelProps) -> Element {
    let class = form_label_classes(props.is_required, &props.class);

    rsx! {
        met_widgets::form::FormLabel {
            text: props.text,
            required: props.is_required,
            r#for: props.r#for,
            class,
        }
    }
}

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
    let size = input_size_to_meteorite(props.scale);
    let class = form_input_classes(props.scale, props.has_error, &props.class);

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
    let size = input_size_to_meteorite(props.scale);
    let class = form_select_classes(props.scale, props.has_error, &props.class);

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
    let class = form_textarea_classes(props.has_error, &props.class);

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
    let class = form_checkbox_classes(&props.class);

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
    let class = form_error_classes(&props.class);

    rsx! {
        met_widgets::form::FormError { message: props.message, class }
    }
}

const fn input_size_to_meteorite(size: InputSize) -> met_core::Size {
    match size {
        InputSize::Small => met_core::Size::Sm,
        InputSize::Medium => met_core::Size::Md,
        InputSize::Large => met_core::Size::Lg,
    }
}

fn form_group_classes(extra_class: &str) -> String {
    join_classes(&["form-group", extra_class])
}

fn form_label_classes(is_required: bool, extra_class: &str) -> String {
    let required_class = if is_required {
        "form-label-required"
    } else {
        ""
    };
    join_classes(&["form-label", required_class, extra_class])
}

fn form_input_classes(size: InputSize, has_error: bool, extra_class: &str) -> String {
    join_classes(&[
        "form-input",
        input_size_class(size),
        form_error_class(has_error),
        extra_class,
    ])
}

fn form_select_classes(size: InputSize, has_error: bool, extra_class: &str) -> String {
    join_classes(&[
        "form-select",
        input_size_class(size),
        form_error_class(has_error),
        extra_class,
    ])
}

fn form_textarea_classes(has_error: bool, extra_class: &str) -> String {
    join_classes(&["form-textarea", form_error_class(has_error), extra_class])
}

fn form_checkbox_classes(extra_class: &str) -> String {
    join_classes(&["form-checkbox", extra_class])
}

fn form_error_classes(extra_class: &str) -> String {
    join_classes(&["form-error-message", extra_class])
}

const fn input_size_class(size: InputSize) -> &'static str {
    match size {
        InputSize::Small => "form-input-sm",
        InputSize::Medium => "",
        InputSize::Large => "form-input-lg",
    }
}

fn form_error_class(has_error: bool) -> &'static str {
    if has_error { "form-input-error" } else { "" }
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

    const EXTRA_CLASS: &str = "custom-form";

    #[test]
    fn input_size_mapping_preserves_large_size() {
        assert_eq!(
            input_size_to_meteorite(InputSize::Large),
            met_core::Size::Lg
        );
    }

    #[test]
    fn form_label_classes_include_required_state() {
        assert_eq!(
            form_label_classes(true, EXTRA_CLASS),
            "form-label form-label-required custom-form"
        );
    }

    #[test]
    fn form_input_classes_include_size_error_and_extra_class() {
        assert_eq!(
            form_input_classes(InputSize::Large, true, EXTRA_CLASS),
            "form-input form-input-lg form-input-error custom-form"
        );
    }

    #[test]
    fn form_select_classes_omit_empty_optional_classes() {
        assert_eq!(
            form_select_classes(InputSize::Medium, false, ""),
            "form-select"
        );
    }
}
