//! Rich editor shells for dynamic parameter fields.

use dioxus::prelude::*;

type ParameterDef = seaglass_viewmodel::display::transformation_registry_types::ParameterDef;
type Values = std::collections::HashMap<String, String>;

pub(super) fn render_sql_query(
    mut value_signal: Signal<String>,
    available_columns: Vec<String>,
    current_params: Values,
    on_change: EventHandler<()>,
) -> Element {
    debug_assert!(available_columns.len() <= available_columns.capacity());
    debug_assert!(current_params.len() <= current_params.capacity());

    let context = super::model::sql_context(&current_params);

    rsx! {
        crate::components::sql_query_editor::SqlQueryEditor {
            value: value_signal.read().clone(),
            available_columns,
            table_name: context.table_name,
            additional_tables_json: context.additional_tables_json,
            on_change: move |new_value: String| {
                value_signal.set(new_value);
                on_change.call(());
            },
        }
    }
}

pub(super) fn render_mapping(
    mut value_signal: Signal<String>,
    param_def: &ParameterDef,
    available_columns: Vec<String>,
    on_change: EventHandler<()>,
) -> Element {
    debug_assert_ne!(param_def.name.len(), 0);
    debug_assert!(available_columns.len() <= available_columns.capacity());

    let current_pairs =
        seaglass_viewmodel::display::format_helpers::parse_column_mapping(&value_signal.read())
            .unwrap_or_default();
    let source_cols = available_columns.clone();
    let target_cols = available_columns;

    rsx! {
        div {
            class: "mapping-editor-wrapper",
            super::super::inputs::VisualMappingEditor {
                source_columns: source_cols,
                target_columns: target_cols,
                initial_mappings: current_pairs,
                on_mapping_change: move |new_mappings: Vec<(String, String)>| {
                    let json = seaglass_viewmodel::display::format_helpers::serialize_column_mapping(
                        &new_mappings,
                    );
                    value_signal.set(json);
                    on_change.call(());
                },
            }
            details {
                class: "mt-xs",
                summary {
                    class: "cursor-pointer text-xs text-secondary",
                    "Form editor"
                }
                super::super::inputs::MappingEditorInput {
                    param_def: param_def.clone(),
                    value_signal,
                    on_change,
                }
            }
        }
    }
}
