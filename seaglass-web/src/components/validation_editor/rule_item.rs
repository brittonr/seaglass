//! Individual validation rule item component

use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_editor_models::{format_rule_type, ValidationRule};

/// Individual validation rule item
#[component]
pub fn ValidationRuleItem(
    rule: ValidationRule,
    is_selected: bool,
    on_select: EventHandler<()>,
    on_delete: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: if is_selected { "validation-rule-item selected" } else { "validation-rule-item" },
            "data-testid": "validation-rule-item",
            onclick: move |_| { on_select.call(()); },

            div {
                class: "rule-header",
                span { class: "rule-column", "{rule.column}" }
                span { class: "rule-type", "{format_rule_type(&rule.rule_type)}" }
            }

            div {
                class: "rule-condition",
                "{rule.condition}"
            }

            div {
                class: "rule-message",
                "{rule.error_message}"
            }

            button {
                class: "btn btn-error btn-sm",
                onclick: move |e| {
                    e.stop_propagation();
                    on_delete.call(());
                },
                "🗑️"
            }
        }
    }
}
