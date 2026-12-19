//! Confirmation dialog shell for operations with validation issues.

use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonVariant};
use seaglass_ui::primitives::{DialogSize, TerminalDialog};

const CANCEL_LABEL: &str = "Cancel";
const OK_LABEL: &str = "OK";
const WARNING_CONFIRM_LABEL: &str = "Proceed Anyway";
const ERROR_TITLE_PREFIX: &str = "❌ Cannot";
const WARNING_TITLE_PREFIX: &str = "⚠️ Confirm";
const INFO_TITLE_SUFFIX: &str = "Information";
const DIALOG_OVERLAY_CLASS: &str = "modal-overlay";
const DIALOG_CONTENT_CLASS: &str = "modal-dialog";
const DIALOG_FOOTER_CLASS: &str = "modal-footer flex gap-md mt-lg justify-end";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ConfirmActionModel {
    variant: ButtonVariant,
    label: &'static str,
}

#[component]
pub fn ValidationDialog(
    validation_result: super::model::ResultData,
    operation_name: String,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let has_errors = validation_result.has_errors();
    let has_warnings = validation_result.has_warnings();
    let is_open = use_signal(|| true);
    let title = validation_dialog_title(has_errors, has_warnings, &operation_name);
    let confirm_action = confirm_action_model(has_errors, has_warnings);

    rsx! {
        TerminalDialog {
            is_open,
            title,
            scale: DialogSize::Medium,
            has_close_button: Some(false),
            on_close: move |_| { on_cancel.call(()); },
            overlay_class: DIALOG_OVERLAY_CLASS,
            content_class: DIALOG_CONTENT_CLASS,
            footer_class: DIALOG_FOOTER_CLASS,
            children: rsx! {
                super::ValidationDisplay { validation_result, show_details: true }
            },
            footer: rsx! {
                Button {
                    variant: ButtonVariant::Secondary,
                    onclick: move |_| { on_cancel.call(()); },
                    {CANCEL_LABEL}
                }
                if let Some(action) = confirm_action {
                    Button {
                        variant: action.variant,
                        onclick: move |_| { on_confirm.call(()); },
                        {action.label}
                    }
                }
            },
        }
    }
}

fn validation_dialog_title(has_errors: bool, has_warnings: bool, operation_name: &str) -> String {
    if has_errors {
        return format!("{ERROR_TITLE_PREFIX} {operation_name}");
    }

    if has_warnings {
        return format!("{WARNING_TITLE_PREFIX} {operation_name}");
    }

    format!("ℹ️ {operation_name} {INFO_TITLE_SUFFIX}")
}

fn confirm_action_model(has_errors: bool, has_warnings: bool) -> Option<ConfirmActionModel> {
    if has_errors {
        return None;
    }

    if has_warnings {
        return Some(ConfirmActionModel {
            variant: ButtonVariant::Warning,
            label: WARNING_CONFIRM_LABEL,
        });
    }

    Some(ConfirmActionModel {
        variant: ButtonVariant::Primary,
        label: OK_LABEL,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPERATION_NAME: &str = "Convert Column";

    #[test]
    fn title_and_confirm_model_allow_clean_operation() {
        let title = validation_dialog_title(false, false, OPERATION_NAME);
        let action = confirm_action_model(false, false);

        assert_eq!(title, "ℹ️ Convert Column Information");
        assert_eq!(
            action,
            Some(ConfirmActionModel {
                variant: ButtonVariant::Primary,
                label: OK_LABEL,
            })
        );
    }

    #[test]
    fn title_and_confirm_model_warn_before_risky_operation() {
        let title = validation_dialog_title(false, true, OPERATION_NAME);
        let action = confirm_action_model(false, true);

        assert_eq!(title, "⚠️ Confirm Convert Column");
        assert_eq!(
            action,
            Some(ConfirmActionModel {
                variant: ButtonVariant::Warning,
                label: WARNING_CONFIRM_LABEL,
            })
        );
    }

    #[test]
    fn error_state_blocks_confirmation_action() {
        let title = validation_dialog_title(true, true, OPERATION_NAME);
        let action = confirm_action_model(true, true);

        assert_eq!(title, "❌ Cannot Convert Column");
        assert_eq!(action, None);
    }
}
