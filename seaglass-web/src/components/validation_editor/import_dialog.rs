//! Import validation dialog component.
//!
//! Pure component: no direct platform I/O. File reading delegated via event handler props.

use dioxus::prelude::*;
use seaglass_constants::z_index;
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};

#[derive(Clone, PartialEq)]
pub struct ImportFileActions {
    pub trigger: EventHandler<()>,
    pub change: EventHandler<()>,
}

#[derive(Clone, PartialEq)]
pub struct ImportDialogActions {
    pub apply: EventHandler<()>,
    pub cancel: EventHandler<()>,
}

#[derive(Props, Clone, PartialEq)]
pub struct ImportValidationDialogProps {
    pub payload: Signal<String>,
    pub failure: Signal<Option<String>>,
    pub actions: ImportDialogActions,
    pub file_actions: ImportFileActions,
}

/// Import validation dialog component
#[component]
pub fn ImportValidationDialog(props: ImportValidationDialogProps) -> Element {
    debug_assert!(props.payload.read().len() <= props.payload.read().capacity());
    debug_assert!(props
        .failure
        .read()
        .as_ref()
        .is_none_or(|msg| !msg.is_empty()));

    rsx! {
        div {
            class: "validation-import-dialog modal-overlay-centered",
            "data-testid": "validation-import-dialog",
            style: "z-index: {z_index::MODAL};",
            h4 { "Import Validation Rules" }
            p { class: "text-secondary text-sm mb-sm", "Paste validation rules below or upload a file:" }
            ImportFileUpload { actions: props.file_actions }
            ImportTextarea { payload: props.payload }
            if let Some(error) = (props.failure)() {
                div {
                    style: "color: var(--color-error); margin-top: var(--space-md); font-size: var(--font-size-sm);",
                    "{error}"
                }
            }
            ImportDialogFooter { actions: props.actions }
        }
    }
}

/// File upload button with hidden input
#[component]
fn ImportFileUpload(actions: ImportFileActions) -> Element {
    let trigger = actions.trigger;
    let change = actions.change;

    rsx! {
        div { class: "mb-sm",
            input {
                id: "validation-file-input", r#type: "file", accept: ".ncl,.json",
                style: "display: none;",
                onchange: move |_| change.call(()),
            }
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                onclick: move |_| trigger.call(()),
                "\u{1f4c1} Choose File"
            }
        }
    }
}

/// Textarea with TOML placeholder example
#[component]
fn ImportTextarea(mut payload: Signal<String>) -> Element {
    rsx! {
        textarea {
            class: "form-textarea form-textarea-xlarge",
            value: "{payload}",
            placeholder: concat!(
                "Paste TOML here, e.g.:\n\n",
                "version = \"1.0\"\n",
                "exported_at = \"2025-01-26T12:00:00Z\"\n",
                "node_name = \"Filter Data\"\n\n",
                "[[rules]]\n",
                "id = \"rule_1\"\n",
                "column = \"age\"\n",
                "condition = \"age >= 18 AND age <= 120\"\n",
                "error_message = \"Age must be between 18 and 120\"\n\n",
                "[rules.rule_type.Range]\n",
                "min = 18.0\n",
                "max = 120.0\n\n",
                "[[rules]]\n",
                "id = \"rule_2\"\n",
                "column = \"email\"\n",
                "condition = \"email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'\"\n",
                "error_message = \"Invalid email format\"\n\n",
                "[rules.rule_type]\n",
                "Pattern = { regex = \"^[^@]+@[^@]+[.][a-z]{2,}$\" }",
            ),
            oninput: move |e| payload.set(e.value()),
        }
    }
}

/// Cancel / Import button row
#[component]
fn ImportDialogFooter(actions: ImportDialogActions) -> Element {
    let apply = actions.apply;
    let cancel = actions.cancel;

    rsx! {
        div {
            class: "modal-footer",
            style: "margin-top: var(--space-lg); display: flex; gap: var(--space-md); justify-content: flex-end;",
            Button { variant: ButtonVariant::Secondary, onclick: move |_| cancel.call(()), "Cancel" }
            Button { variant: ButtonVariant::Primary, onclick: move |_| apply.call(()), "Import" }
        }
    }
}
