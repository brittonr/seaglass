//! Modal dialog for saving layout presets.
//!
//! Why a separate module: Modal dialogs have their own lifecycle concerns
//! (visibility, input handling, action callbacks). Isolating the dialog
//! keeps the orchestrator free of modal state management complexity.

use crate::services::flexible_docking_service::FlexibleDockingService;
use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonVariant};
use seaglass_ui::primitives::{DialogSize, TerminalDialog};

use super::layout_presets::save_preset;

const CANCEL_LABEL: &str = "Cancel";
const DIALOG_CONTENT_CLASS: &str = "modal-dialog";
const DIALOG_FOOTER_CLASS: &str = "modal-buttons";
const DIALOG_OVERLAY_CLASS: &str = "modal-backdrop";
const PRESET_DIALOG_TEST_ID: &str = "preset-dialog";
const PRESET_DIALOG_TITLE: &str = "Save Layout Preset";
const PRESET_NAME_PLACEHOLDER: &str = "Enter preset name...";
const SAVE_LABEL: &str = "Save";

fn can_save_preset_name(name: &str) -> bool {
    !name.trim().is_empty()
}

fn preset_dialog_title() -> String {
    PRESET_DIALOG_TITLE.to_string()
}

/// Modal dialog for naming and saving a layout preset.
///
/// Why controlled visibility via signal: The parent orchestrator owns the
/// visibility state, allowing it to coordinate with other UI elements
/// and respond to save completion.
#[component]
pub fn SavePresetDialog(show: Signal<bool>, docking_service: FlexibleDockingService) -> Element {
    let mut preset_name = use_signal(String::new);

    if !show() {
        return rsx! {};
    }

    rsx! {
        TerminalDialog {
            is_open: show,
            title: preset_dialog_title(),
            scale: DialogSize::Medium,
            testid: Some(PRESET_DIALOG_TEST_ID),
            overlay_class: DIALOG_OVERLAY_CLASS,
            content_class: DIALOG_CONTENT_CLASS,
            footer_class: DIALOG_FOOTER_CLASS,
            on_close: move |_| {
                show.set(false);
                preset_name.set(String::new());
            },
            children: rsx! {
                input {
                    class: "preset-name-input",
                    value: "{preset_name()}",
                    placeholder: PRESET_NAME_PLACEHOLDER,
                    oninput: move |e| { preset_name.set(e.value()); },
                }
            },
            footer: rsx! {
                Button {
                    variant: ButtonVariant::Primary,
                    is_disabled: !can_save_preset_name(&preset_name()),
                    onclick: {
                        let docking_service = docking_service.clone();
                        move |_| {
                            let name = preset_name();
                            if can_save_preset_name(&name) {
                                save_preset(&name, &docking_service);
                                show.set(false);
                                preset_name.set(String::new());
                            }
                        }
                    },
                    {SAVE_LABEL}
                }

                Button {
                    variant: ButtonVariant::Secondary,
                    onclick: move |_| {
                        show.set(false);
                        preset_name.set(String::new());
                    },
                    {CANCEL_LABEL}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PRESET_NAME: &str = "Analyst layout";
    const WHITESPACE_PRESET_NAME: &str = "   ";

    #[test]
    fn preset_dialog_title_uses_stable_terminal_dialog_title() {
        assert_eq!(preset_dialog_title(), PRESET_DIALOG_TITLE);
    }

    #[test]
    fn preset_dialog_save_accepts_non_empty_names() {
        assert!(can_save_preset_name(VALID_PRESET_NAME));
    }

    #[test]
    fn preset_dialog_save_rejects_empty_or_whitespace_names() {
        assert!(!can_save_preset_name(""));
        assert!(!can_save_preset_name(WHITESPACE_PRESET_NAME));
    }
}
