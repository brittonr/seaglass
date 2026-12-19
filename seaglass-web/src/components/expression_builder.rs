use crate::components::sql_autocomplete::SqlAutocomplete;
use crate::services::sql_service::{insert_else_clause, insert_when_clause};
use dioxus::prelude::*;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports Seaglass UI adapters instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
use seaglass_viewmodel::display::ui_display_helpers::{
    generate_case_template, generate_searched_case_template,
};

#[derive(Props, Clone, PartialEq)]
pub struct ExpressionBuilderProps {
    pub value: String,
    pub on_change: EventHandler<String>,
    pub available_columns: Vec<String>,
    pub column_name: String,
    pub placeholder: String,
}

/// A specialized expression builder for CASE expressions used in value mapping
#[component]
pub fn ExpressionBuilder(props: ExpressionBuilderProps) -> Element {
    let mut show_helper = use_signal(|| false);
    let mut expression = use_signal(|| props.value.clone());

    // Update expression when props change — guard against no-op re-sets
    use_effect(move || {
        if expression() != props.value {
            expression.set(props.value.clone());
        }
    });

    // Generate template based on column name
    let case_template = generate_case_template(&props.column_name);
    let simple_case_template = generate_searched_case_template(&props.column_name);

    rsx! {
        div {
            class: "expression-builder flex flex-col gap-sm",
            "data-testid": "expression-builder",

            // Helper toggle
            div {
                class: "flex justify-between items-center mb-xs",
                label {
                    class: "text-sm font-medium",
                    "Value Mapping Expression"
                }
                Button {
                    variant: ButtonVariant::Secondary,
                    scale: ButtonSize::Small,
                    class: "btn-ghost",
                    onclick: move |_| { show_helper.toggle(); },
                    if show_helper() { "Hide Help ▲" } else { "Show Help ▼" }
                }
            }

            // Helper section
            if show_helper() {
                ExpressionHelpPanel {
                    case_template,
                    simple_case_template,
                    column_name: props.column_name.clone(),
                    expression,
                    on_change: props.on_change,
                }
            }

            // Expression input with SQL autocomplete
            SqlAutocomplete {
                value: expression(),
                on_change: move |new_value: String| {
                    expression.set(new_value.clone());
                    props.on_change.call(new_value);
                },
                available_columns: props.available_columns.clone(),
                placeholder: props.placeholder.clone(),
                is_disabled: false,
                class: "expression-input".to_string(),
            }

            ExpressionQuickActions { expression, on_change: props.on_change }
        }
    }
}

/// Quick action buttons for WHEN, ELSE, and Clear.
#[component]
fn ExpressionQuickActions(
    mut expression: Signal<String>,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        div {
            class: "quick-actions flex gap-xs",
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                class: "btn-ghost",
                onclick: move |_| {
                    if let Some(new_expr) = insert_when_clause(&expression()) {
                        expression.set(new_expr.clone());
                        on_change.call(new_expr);
                    }
                },
                "➕ Add WHEN"
            }
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                class: "btn-ghost",
                onclick: move |_| {
                    if let Some(new_expr) = insert_else_clause(&expression()) {
                        expression.set(new_expr.clone());
                        on_change.call(new_expr);
                    }
                },
                "➕ Add ELSE"
            }
            if !expression().is_empty() {
                Button {
                    variant: ButtonVariant::Error,
                    scale: ButtonSize::Small,
                    class: "btn-ghost",
                    onclick: move |_| {
                        expression.set(String::new());
                        on_change.call(String::new());
                    },
                    "✕ Clear"
                }
            }
        }
    }
}

/// Help panel with CASE expression templates and tips.
#[component]
fn ExpressionHelpPanel(
    case_template: String,
    simple_case_template: String,
    column_name: String,
    mut expression: Signal<String>,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        div {
            class: "help-section bg-secondary p-sm mb-sm text-xs",
            style: "font-family: var(--font-mono);",

            div {
                class: "mb-xs",
                strong { "Simple CASE (exact matches):" }
                pre { class: "mt-xs p-xs bg-secondary overflow-x-auto", "{case_template}" }
                Button {
                    variant: ButtonVariant::Primary,
                    scale: ButtonSize::Small,
                    class: "mt-xs",
                    onclick: move |_| { expression.set(case_template.clone()); on_change.call(case_template.clone()); },
                    "Use Template"
                }
            }

            div {
                class: "mb-xs",
                strong { "Complex CASE (conditions):" }
                pre { class: "mt-xs p-xs bg-secondary overflow-x-auto", "{simple_case_template}" }
                Button {
                    variant: ButtonVariant::Primary,
                    scale: ButtonSize::Small,
                    class: "mt-xs",
                    onclick: move |_| { expression.set(simple_case_template.clone()); on_change.call(simple_case_template.clone()); },
                    "Use Template"
                }
            }

            div {
                class: "mt-sm",
                strong { "Tips:" }
                ul {
                    class: "list-disc list-inside mt-xs space-y-1",
                    li { "Use single quotes for string values: 'active'" }
                    li { "Numbers don't need quotes: 42" }
                    li { "Column names can reference: {column_name}" }
                    li { "Supports operators: =, !=, <, >, <=, >=, AND, OR" }
                    li { "Functions: UPPER(), LOWER(), TRIM(), etc." }
                }
            }
        }
    }
}
