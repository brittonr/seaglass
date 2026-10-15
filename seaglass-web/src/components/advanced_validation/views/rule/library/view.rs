use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::{
    AdvancedValidationRule, RuleCategory, Severity,
};

#[component]
pub fn RuleLibraryView(
    rules: Vec<AdvancedValidationRule>,
    on_rule_edit: EventHandler<AdvancedValidationRule>,
    on_rule_delete: EventHandler<String>,
    on_rule_toggle: EventHandler<(String, bool)>,
) -> Element {
    let search_query = use_signal(String::new);
    let selected_type = use_signal(|| None::<RuleCategory>);
    let selected_severity = use_signal(|| None::<Severity>);

    let query = search_query().to_lowercase();
    let filtered_rules: Vec<AdvancedValidationRule> = rules
        .iter()
        .filter(|rule| {
            (query.is_empty()
                || rule.name.to_lowercase().contains(&query)
                || rule.description.to_lowercase().contains(&query))
                && selected_type()
                    .as_ref()
                    .map(|category| &rule.rule_type == category)
                    .unwrap_or(true)
                && selected_severity()
                    .as_ref()
                    .map(|severity| &rule.severity == severity)
                    .unwrap_or(true)
        })
        .cloned()
        .collect();

    rsx! {
        div {
            class: "rule-library-view max-w-1200 m-auto",
            "data-testid": "rule-library-view",

            div {
                class: "mb-lg",
                h3 { class: "text-base mb-sm", "📚 Rule Library" }
                p { class: "text-secondary", "Manage and organize your validation rules" }
            }

            RuleFilters { search_query, selected_type, selected_severity }

            div { class: "mb-md text-secondary text-sm", "Showing {filtered_rules.len()} of {rules.len()} rules" }
            RuleGrid { filtered_rules, on_rule_edit, on_rule_delete, on_rule_toggle }
        }
    }
}

/// Search input + type/severity filter dropdowns.
#[component]
fn RuleFilters(
    mut search_query: Signal<String>,
    mut selected_type: Signal<Option<RuleCategory>>,
    mut selected_severity: Signal<Option<Severity>>,
) -> Element {
    rsx! {
        div {
            class: "filters flex gap-md mb-lg flex-wrap",
            input {
                r#type: "text",
                placeholder: "Search rules...",
                value: "{search_query}",
                class: "flex-1 p-sm border",
                oninput: move |event| { search_query.set(event.value()); },
            }
            select {
                class: "p-sm border",
                onchange: move |event| {
                    selected_type.set(if event.value().is_empty() {
                        None
                    } else {
                        super::model::parse_category(&event.value())
                    });
                },
                option { value: "", "All Types" }
                option { value: "custom", "Custom" }
                option { value: "data_quality", "Data Quality" }
                option { value: "cross_pipeline", "Cross Pipeline" }
                option { value: "schema", "Schema" }
                option { value: "business_logic", "Business Logic" }
            }
            select {
                class: "p-sm border",
                onchange: move |event| {
                    selected_severity.set(if event.value().is_empty() {
                        None
                    } else {
                        super::model::parse_severity(&event.value())
                    });
                },
                option { value: "", "All Severities" }
                option { value: "error", "❌ Error" }
                option { value: "warning", "⚠️ Warning" }
                option { value: "info", "ℹ️ Info" }
            }
        }
    }
}

/// Grid of rule cards, or empty state.
#[component]
fn RuleGrid(
    filtered_rules: Vec<AdvancedValidationRule>,
    on_rule_edit: EventHandler<AdvancedValidationRule>,
    on_rule_delete: EventHandler<String>,
    on_rule_toggle: EventHandler<(String, bool)>,
) -> Element {
    if filtered_rules.is_empty() {
        return rsx! {
            div {
                class: "text-center p-lg text-secondary",
                p { class: "text-lg mb-sm", "No rules found" }
                p { class: "text-sm", "Try adjusting your search criteria or create a new rule" }
            }
        };
    }
    rsx! {
        div {
            class: "rules-grid grid grid-gap-md",
            for rule in filtered_rules.iter() {
                RuleCard {
                    key: "{rule.id}",
                    rule: rule.clone(),
                    on_edit: on_rule_edit,
                    on_delete: on_rule_delete,
                    on_toggle: on_rule_toggle,
                }
            }
        }
    }
}

#[component]
fn RuleCard(
    rule: AdvancedValidationRule,
    on_edit: EventHandler<AdvancedValidationRule>,
    on_delete: EventHandler<String>,
    on_toggle: EventHandler<(String, bool)>,
) -> Element {
    let type_color = match rule.rule_type {
        RuleCategory::Custom => "var(--color-accent-primary)",
        RuleCategory::DataQuality => "var(--color-success)",
        RuleCategory::CrossPipeline => "var(--color-accent-secondary)",
        RuleCategory::Schema => "var(--color-warning)",
        RuleCategory::BusinessLogic => "var(--color-error)",
    };
    let severity_icon = match rule.severity {
        Severity::Error => "❌",
        Severity::Warning => "⚠️",
        Severity::Info => "ℹ️",
        Severity::Critical => "🚨",
    };
    let rid_toggle = rule.id.clone();
    let rid_delete = rule.id.clone();
    let rule_for_edit = rule.clone();

    rsx! {
        div {
            class: "rule-card card p-md",

            RuleCardHeader {
                rule: rule.clone(),
                severity_icon,
                type_color,
                rid_toggle,
                rid_delete,
                rule_for_edit,
                on_edit,
                on_delete,
                on_toggle,
            }
            p { class: "mb-sm text-secondary text-sm", "{rule.description}" }
            RuleCardMeta { rule: rule.clone() }
        }
    }
}

#[component]
fn RuleCardHeader(
    rule: AdvancedValidationRule,
    severity_icon: &'static str,
    type_color: &'static str,
    rid_toggle: String,
    rid_delete: String,
    rule_for_edit: AdvancedValidationRule,
    on_edit: EventHandler<AdvancedValidationRule>,
    on_delete: EventHandler<String>,
    on_toggle: EventHandler<(String, bool)>,
) -> Element {
    rsx! {
        div {
            class: "flex justify-between items-start mb-sm",
            div {
                class: "flex-1",
                div {
                    class: "flex items-center gap-xs mb-xs",
                    h4 { class: "text-lg", "{rule.name}" }
                    span { class: "text-lg", "{severity_icon}" }
                }
                span {
                    class: "badge text-xs font-semibold",
                    style: "background: {type_color}22; color: {type_color};",
                    "{rule.rule_type:?}"
                }
            }
            div {
                class: "flex gap-xs items-center",
                label {
                    class: "switch flex items-center",
                    input {
                        r#type: "checkbox",
                        checked: rule.enabled,
                        class: "mr-xs",
                        onchange: move |event| { on_toggle.call((rid_toggle.clone(), event.checked())); },
                    }
                    span { class: "text-sm text-secondary", if rule.enabled { "Enabled" } else { "Disabled" } }
                }
                button {
                    class: "btn btn-xs btn-secondary",
                    onclick: move |_| { on_edit.call(rule_for_edit.clone()); },
                    "✏️ Edit"
                }
                button {
                    class: "btn btn-xs btn-error",
                    onclick: move |_| { on_delete.call(rid_delete.clone()); },
                    "🗑️"
                }
            }
        }
    }
}

#[component]
fn RuleCardMeta(rule: AdvancedValidationRule) -> Element {
    rsx! {
        div {
            class: "flex gap-md flex-wrap text-xs text-secondary",
            if !rule.applies_to_nodes.is_empty() {
                div { "📍 Nodes: {rule.applies_to_nodes.join(\", \")}" }
            }
            if !rule.applies_to_columns.is_empty() {
                div { "📊 Columns: {rule.applies_to_columns.join(\", \")}" }
            }
            if let Some(author) = &rule.author {
                div { "👤 {author}" }
            }
            div { "📅 {rule.created_at.format(\"%Y-%m-%d\")}" }
            if !rule.tags.is_empty() {
                div {
                    class: "flex gap-xs",
                    "🏷️ "
                    for tag in &rule.tags {
                        span { key: "{tag}", class: "tag-container p-xs", "{tag}" }
                    }
                }
            }
        }
    }
}
