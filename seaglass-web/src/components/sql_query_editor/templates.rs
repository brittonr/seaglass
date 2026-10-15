//! Template panel sub-component for the SQL query editor.

use dioxus::prelude::*;
use seaglass_viewmodel::display::sql_query_editor_logic::{
    expand_sql_template, SqlTemplate, SqlTemplateCategory, SqlTemplateExpansion, SQL_TEMPLATES,
};

/// Props for the template panel.
#[derive(Props, Clone, PartialEq)]
pub struct TemplatePanelProps {
    pub table_name: String,
    pub columns: Vec<String>,
    pub additional_tables: Vec<String>,
    pub on_select: EventHandler<String>,
    pub on_close: EventHandler<()>,
}

/// Collapsible template panel with category tabs.
#[component]
pub fn TemplatePanel(props: TemplatePanelProps) -> Element {
    let mut selected_category = use_signal(|| SqlTemplateCategory::Basic);

    let templates: Vec<&SqlTemplate> = SQL_TEMPLATES
        .iter()
        .filter(|t| t.category == selected_category())
        .collect();

    rsx! {
        div {
            class: "sql-template-panel",
            "data-testid": "sql-template-panel",

            // Category tabs
            div {
                class: "sql-template-categories",
                for category in SqlTemplateCategory::ALL {
                    button {
                        key: "{category:?}",
                        class: if *category == selected_category() { "sql-template-cat active" } else { "sql-template-cat" },
                        onclick: move |_| selected_category.set(*category),
                        "{category.label()}"
                    }
                }
            }

            // Template list
            div {
                class: "sql-template-list",
                for template in &templates {
                    {
                        let pattern = template.pattern.to_string();
                        let table_name = props.table_name.clone();
                        let columns = props.columns.clone();
                        let additional = props.additional_tables.clone();
                        let on_select = props.on_select;
                        let on_close = props.on_close;
                        rsx! {
                            button {
                                class: "sql-template-item",
                                onclick: move |_| {
                                    let expanded = expand_sql_template(SqlTemplateExpansion {
                                        pattern: &pattern,
                                        table_name: &table_name,
                                        columns: &columns,
                                        additional_tables: &additional,
                                    });
                                    on_select.call(expanded);
                                    on_close.call(());
                                },
                                div { class: "sql-template-name", "{template.name}" }
                                code { class: "sql-template-pattern", "{template.pattern}" }
                                div { class: "sql-template-desc", "{template.description}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
