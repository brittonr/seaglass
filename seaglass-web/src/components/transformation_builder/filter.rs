//! SQL WHERE clause editor for transformation filters.

use dioxus::prelude::*;

type Values = std::collections::HashMap<String, String>;

const DEFAULT_CATEGORY: &str = "Range";
const TEMPLATE_CATEGORIES: &[&str] = &["Range", "Text", "Null", "List", "Complex"];

/// Props for SQL WHERE editor.
#[derive(Props, Clone, PartialEq)]
pub struct SqlWhereEditorProps {
    /// Current WHERE clause value.
    pub value: String,
    /// Available columns.
    pub available_columns: Vec<String>,
    /// Callback when value changes.
    pub on_change: EventHandler<String>,
    /// Optional sample data for preview.
    pub sample_data: Option<Vec<Values>>,
}

/// Templates panel with categories and template list.
fn templates_panel(
    mut selected_category: Signal<String>,
    available_columns: Vec<String>,
    on_change: EventHandler<String>,
    mut show_templates: Signal<bool>,
) -> Element {
    rsx! {
        div {
            class: "template-panel",
            "data-testid": "sql-where-editor",
            h4 { class: "template-panel__heading", "WHERE Clause Templates" }
            div {
                class: "template-panel__tabs",
                for category in TEMPLATE_CATEGORIES {
                    button {
                        key: "{category}",
                        class: if selected_category().as_str() == *category {
                            "btn btn-sm btn-primary"
                        } else {
                            "btn btn-sm btn-secondary"
                        },
                        onclick: move |_| { selected_category.set((*category).to_string()); },
                        "{category}"
                    }
                }
            }
            div {
                class: "template-list",
                for template in crate::services::sql_service::where_templates::WHERE_TEMPLATES
                    .iter()
                    .filter(|template| template.category == selected_category().as_str())
                {
                    {
                        let template_name = template.name;
                        let template_pattern = template.pattern.to_string();
                        let available_cols_clone = available_columns.clone();
                        let on_change_clone = on_change;
                        rsx! {
                            div {
                                key: "{template_name}",
                                class: "template-card",
                                onclick: move |_| {
                                    let result = seaglass_viewmodel::display::ui_display_helpers::apply_where_template(
                                        &template_pattern,
                                        &available_cols_clone,
                                    );
                                    on_change_clone.call(result);
                                    show_templates.set(false);
                                },
                                div { class: "font-medium text-sm", "{template.name}" }
                                code { class: "template-card__pattern", "{template.pattern}" }
                                p { class: "template-card__description", "{template.description}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Quick insert buttons for common SQL keywords.
fn quick_helpers(value: String, on_change: EventHandler<String>) -> Element {
    rsx! {
        div {
            class: "quick-helpers",
            span { class: "text-sm text-secondary", "Quick insert:" }
            for (text, insert) in [
                ("AND", " AND "),
                ("OR", " OR "),
                ("NOT", "NOT "),
                ("IN", " IN []"),
                ("NULL", " IS NULL"),
                ("( )", "()"),
            ] {
                {
                    let value_clone = value.clone();
                    let on_change_clone = on_change;
                    let insert_str = insert.to_string();
                    rsx! {
                        button {
                            class: "btn btn-xs btn-secondary",
                            onclick: move |_| {
                                let current = value_clone.clone();
                                on_change_clone.call(format!("{current}{insert_str}"));
                            },
                            "{text}"
                        }
                    }
                }
            }
        }
    }
}

/// Column reference section with clickable badges.
fn column_reference(
    available_columns: Vec<String>,
    value: String,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        if !available_columns.is_empty() {
            div {
                class: "mb-sm",
                span { class: "text-sm text-secondary mr-sm", "Available columns:" }
                div {
                    class: "column-badges",
                    for column in &available_columns {
                        {
                            let value_clone = value.clone();
                            let on_change_clone = on_change;
                            let column_str = column.clone();
                            rsx! {
                                seaglass_ui::components::tooltip::Tooltip {
                                    key: "{column_str}",
                                    tooltip: "Click to insert column name".to_string(),
                                    div {
                                        class: "inline-block cursor-pointer",
                                        onclick: move |_| {
                                            let current = value_clone.clone();
                                            let insert = if current.is_empty() || current.ends_with(' ') {
                                                column_str.clone()
                                            } else {
                                                format!(" {column_str}")
                                            };
                                            on_change_clone.call(format!("{current}{insert}"));
                                        },
                                        seaglass_ui::components::badge::Badge {
                                            variant: seaglass_ui::components::badge::BadgeVariant::Default,
                                            "{column}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Enhanced SQL WHERE clause editor with templates and preview.
#[component]
pub fn SqlWhereEditor(props: SqlWhereEditorProps) -> Element {
    let mut show_templates = use_signal(|| false);
    let selected_category = use_signal(|| DEFAULT_CATEGORY.to_string());
    let mut preview_error = use_signal(|| None::<String>);
    let mut matching_rows = use_signal(Vec::<usize>::new);

    let value_for_effect = props.value.clone();
    let sample_data_for_effect = props.sample_data.clone();
    use_effect(move || {
        super::preview::update(
            &value_for_effect,
            &sample_data_for_effect,
            &mut preview_error,
            &mut matching_rows,
        );
    });

    rsx! {
        div {
            class: "sql-where-editor",
            div {
                class: "flex justify-between items-center mb-sm",
                h3 {
                    class: "text-lg font-semibold",
                    "WHERE Clause "
                    seaglass_ui::components::badge::Badge {
                        variant: seaglass_ui::components::badge::BadgeVariant::Default,
                        text: "Optional",
                    }
                }
                button {
                    class: "btn btn-sm btn-secondary",
                    onclick: move |_| { show_templates.set(!show_templates()); },
                    "📋 Templates"
                }
            }
            div {
                class: "mb-md",
                crate::components::sql_autocomplete::SqlAutocomplete {
                    value: props.value.clone(),
                    on_change: move |value| props.on_change.call(value),
                    available_columns: props.available_columns.clone(),
                    placeholder: "e.g., age > 18 AND status = 'active'".to_string(),
                    is_disabled: false,
                    class: "w-full".to_string(),
                }
                if let Some(error) = preview_error() {
                    p { class: "text--error text-sm mt-xs", "⚠️ {error}" }
                }
            }
            if show_templates() {
                {templates_panel(selected_category, props.available_columns.clone(), props.on_change, show_templates)}
            }
            {quick_helpers(props.value.clone(), props.on_change)}
            {column_reference(props.available_columns.clone(), props.value.clone(), props.on_change)}
            {super::preview::section(props.sample_data.clone(), props.value.clone(), preview_error, matching_rows)}
        }
    }
}
