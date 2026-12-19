//! Grouping and labeling widgets for form controls.

use dioxus::prelude::*;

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
    let class = super::styles::form_group_classes(&props.class);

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
    let class = super::styles::form_label_classes(props.is_required, &props.class);

    rsx! {
        met_widgets::form::FormLabel {
            text: props.text,
            required: props.is_required,
            r#for: props.r#for,
            class,
        }
    }
}
