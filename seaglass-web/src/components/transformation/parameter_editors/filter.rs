//! Imperative shell: filter WHERE clause editor component.
//!
//! This component provides an SQL autocomplete editor for filter transformation WHERE clauses
//! with validation and real-time feedback.

use dioxus::prelude::*;

#[component]
pub fn FilterWhereEditor(
    node_n: usize,
    transformation_n: usize,
    initial_where_clause: String,
    available_columns: Vec<String>,
    node_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Element {
    let mut where_clause_signal = use_signal(move || initial_where_clause.clone());

    rsx! {
        div {
            class: "filter-condition-compact flex flex-col gap-sm",
            "data-testid": "filter-editor",

            div { class: "where-clause-label text-xs font-medium text-primary", "WHERE Condition:" }

            div { class: "relative",
                crate::components::sql_autocomplete::SqlAutocomplete {
                    value: where_clause_signal(),
                    on_change: move |new_value: String| {
                        where_clause_signal.set(new_value.clone());
                        if let Err(error) = crate::components::transformation::validation::validate_where_clause_and_save(
                            crate::components::transformation::validation::WhereClauseSaveArgs {
                                where_clause: new_value,
                                node: node_n,
                                transformation: transformation_n,
                                node_radio: &node_radio,
                                command_history_radio: &command_history_radio,
                            },
                        ) {
                            tracing::warn!("Failed to save WHERE clause: {error}");
                        }
                    },
                    available_columns: available_columns.clone(),
                    placeholder: "e.g., age > 18 AND status = 'active'".to_string(),
                    is_disabled: false,
                    class: "where-clause-autocomplete compact".to_string(),
                }
            }

            div { class: "where-clause-help text-xs text-secondary mt-xs",
                "💡 Examples: age >= 21 • country = 'US' • status IN ['active', 'pending'] • name MATCHES '@email'"
            }
        }
    }
}
