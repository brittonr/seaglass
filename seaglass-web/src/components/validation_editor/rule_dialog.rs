//! Dialog for adding/editing validation rules

#![allow(dead_code)]
use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonVariant};
use seaglass_validation_viewmodel::validation_editor_models::ValidationRule;
use seaglass_validation_viewmodel::validation_editor_models::ValidationRuleDef;
use seaglass_viewmodel::display::format_helpers::format_condition;

struct InitRuleArgs {
    rule: Option<ValidationRule>,
    rule_type: Signal<String>,
    min: Signal<String>,
    max: Signal<String>,
    pattern: Signal<String>,
    custom_expression: Signal<String>,
}

/// Dialog for adding/editing validation rules
#[component]
pub fn ValidationRuleDialog(
    rule: Option<ValidationRule>,
    on_save: EventHandler<ValidationRule>,
    on_cancel: EventHandler<()>,
) -> Element {
    debug_assert!(rule.as_ref().is_none_or(|existing| !existing.id.is_empty()));
    debug_assert!(rule
        .as_ref()
        .is_none_or(|existing| !existing.column.is_empty()));

    let is_edit = rule.is_some();
    let column = use_signal(|| rule.as_ref().map(|r| r.column.clone()).unwrap_or_default());
    let rule_type = use_signal(|| "range".to_string());
    let min = use_signal(String::new);
    let max = use_signal(String::new);
    let pattern = use_signal(String::new);
    let custom_expression = use_signal(String::new);
    let error_message = use_signal(|| {
        rule.as_ref()
            .map(|r| r.error_message.clone())
            .unwrap_or_default()
    });

    let rule_for_effect = rule.clone();
    let rule_for_save = rule.clone();

    init_from_rule(InitRuleArgs {
        rule: rule_for_effect,
        rule_type,
        min,
        max,
        pattern,
        custom_expression,
    });

    rsx! {
        div {
            class: "validation-rule-dialog",
            "data-testid": "validation-rule-dialog",

            h4 { if is_edit { "Edit Validation Rule" } else { "Add Validation Rule" } }

            ColumnInput { column }
            RuleTypeSelector { rule_type }
            RuleTypeInputs { rule_type, min, max, pattern, custom_expression }
            ErrorMessageInput { error_message }

            DialogFooter {
                column, rule_type, min, max, pattern,
                custom_expression, error_message, rule_for_save,
                on_save, on_cancel,
            }
        }
    }
}

// =============================================================================
// Init
// =============================================================================

fn init_from_rule(args: InitRuleArgs) {
    let InitRuleArgs {
        rule,
        mut rule_type,
        mut min,
        mut max,
        mut pattern,
        mut custom_expression,
    } = args;
    if let Some(existing) = rule.as_ref() {
        debug_assert_ne!(existing.id.len(), 0);
        debug_assert_ne!(existing.column.len(), 0);
    }

    use_effect(move || {
        if let Some(rule) = &rule {
            match &rule.rule_type {
                ValidationRuleDef::Range {
                    min: lower,
                    max: upper,
                } => {
                    rule_type.set("range".to_string());
                    min.set(lower.map(|v| v.to_string()).unwrap_or_default());
                    max.set(upper.map(|v| v.to_string()).unwrap_or_default());
                }
                ValidationRuleDef::Pattern { regex } => {
                    rule_type.set("pattern".to_string());
                    pattern.set(regex.clone());
                }
                ValidationRuleDef::Required => rule_type.set("required".to_string()),
                ValidationRuleDef::Unique => rule_type.set("unique".to_string()),
                ValidationRuleDef::Custom { expression } => {
                    rule_type.set("custom".to_string());
                    custom_expression.set(expression.clone());
                }
            }
        }
    });
}

// =============================================================================
// Sub-components
// =============================================================================

#[component]
fn ColumnInput(mut column: Signal<String>) -> Element {
    rsx! {
        div {
            class: "form-group",
            label { "Column:" }
            input {
                r#type: "text", value: "{column}", placeholder: "Enter column name",
                oninput: move |e| { column.set(e.value()); },
            }
        }
    }
}

#[component]
fn RuleTypeSelector(mut rule_type: Signal<String>) -> Element {
    rsx! {
        div {
            class: "form-group",
            label { "Rule Type:" }
            select {
                class: "form-select", value: "{rule_type}",
                onchange: move |e| { rule_type.set(e.value()); },
                option { value: "range", "Range (Min/Max)" }
                option { value: "pattern", "Pattern (Regex)" }
                option { value: "required", "Required (Not Null)" }
                option { value: "unique", "Unique Values" }
                option { value: "custom", "Custom Expression" }
            }
        }
    }
}

#[component]
fn RuleTypeInputs(
    rule_type: Signal<String>,
    mut min: Signal<String>,
    mut max: Signal<String>,
    mut pattern: Signal<String>,
    mut custom_expression: Signal<String>,
) -> Element {
    match rule_type().as_str() {
        "range" => rsx! {
            div {
                class: "form-row",
                div { class: "form-group half",
                    label { "Min Value:" }
                    input { r#type: "number", value: "{min}", placeholder: "Optional",
                        oninput: move |e| { min.set(e.value()); } }
                }
                div { class: "form-group half",
                    label { "Max Value:" }
                    input { r#type: "number", value: "{max}", placeholder: "Optional",
                        oninput: move |e| { max.set(e.value()); } }
                }
            }
        },
        "pattern" => rsx! {
            div { class: "form-group",
                label { "Regex Pattern:" }
                input { r#type: "text", value: "{pattern}", placeholder: "e.g., ^[A-Z]{{2}}\\d{{4}}$",
                    oninput: move |e| { pattern.set(e.value()); } }
            }
        },
        "custom" => rsx! {
            div { class: "form-group",
                label { "Custom Expression:" }
                textarea { value: "{custom_expression}", placeholder: "e.g., age >= 18 AND age <= 65",
                    rows: "3", oninput: move |e| { custom_expression.set(e.value()); } }
            }
        },
        _ => rsx! { div {} },
    }
}

#[component]
fn ErrorMessageInput(mut error_message: Signal<String>) -> Element {
    rsx! {
        div {
            class: "form-group",
            label { "Error Message:" }
            input {
                r#type: "text", value: "{error_message}",
                placeholder: "Message to show when validation fails",
                oninput: move |e| { error_message.set(e.value()); },
            }
        }
    }
}

#[component]
fn DialogFooter(
    column: Signal<String>,
    rule_type: Signal<String>,
    min: Signal<String>,
    max: Signal<String>,
    pattern: Signal<String>,
    custom_expression: Signal<String>,
    error_message: Signal<String>,
    rule_for_save: Option<ValidationRule>,
    on_save: EventHandler<ValidationRule>,
    on_cancel: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "modal-footer",
            Button {
                variant: ButtonVariant::Secondary,
                onclick: move |_| { on_cancel.call(()); },
                "Cancel"
            }
            Button {
                variant: ButtonVariant::Primary,
                onclick: move |_| {
                    let rule_type_value = seaglass_validation_viewmodel::validation_editor_logic::parse_rule_type_from_form(
                        &rule_type(), &min(), &max(), &pattern(), &custom_expression(),
                    );
                    let condition = format_condition(&column(), &rule_type_value);
                    let id = if let Some(ref r) = rule_for_save {
                        r.id.clone()
                    } else {
                        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        format!("rule_{}", COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
                    };
                    let msg = if error_message().is_empty() {
                        seaglass_validation_viewmodel::validation_editor_logic::generate_default_message(&column(), &rule_type_value)
                    } else {
                        error_message()
                    };
                    on_save.call(ValidationRule { id, column: column(), condition, error_message: msg, rule_type: rule_type_value });
                },
                "Save"
            }
        }
    }
}
